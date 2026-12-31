use std::fmt;
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Says which entity something refers to, even after it died and its place was used again.
pub struct Id<T> {
    index: u32,
    /// How many entities used the place before.
    generation: u32,
    kind: PhantomData<fn() -> T>,
}

/// All the entities of one kind.
///
/// During a tick everybody sees the same ones: what is born or dies does it in [`clean`]. Each
/// entity stays in the same place for its whole life, and the places of the dead are used again.
///
/// [`clean`]: Self::clean
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entities<T> {
    places: Vec<Place<T>>,
    /// The empty places. The last one is used first.
    free: Vec<u32>,
    /// Where somebody was born or died since the last `clean`, so that it does not walk them all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changed: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Place<T> {
    generation: u32,
    content: Content<T>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Content<T> {
    Empty,
    /// Exists from the next `clean` on.
    Born(T),
    Alive(T),
    /// Exists until the next `clean`.
    Dying(T),
}

impl<T> Default for Entities<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Entities<T> {
    pub const fn new() -> Self {
        Self { places: Vec::new(), free: Vec::new(), changed: Vec::new() }
    }

    /// Adds an entity, that exists from the next [`clean`](Self::clean) on.
    pub fn spawn(&mut self, entity: T) -> Id<T> {
        let index = self.free.pop().unwrap_or_else(|| {
            self.places.push(Place { generation: 0, content: Content::Empty });
            // Four thousand million entities do not fit in memory.
            (self.places.len() - 1) as u32
        });
        let place = &mut self.places[index as usize];
        place.content = Content::Born(entity);
        self.changed.push(index);
        Id { index, generation: place.generation, kind: PhantomData }
    }

    /// Marks an entity as dead. It still exists until the next [`clean`](Self::clean). Returns true
    /// only the first time, so that two bullets in the same tick do not count as two deaths.
    pub fn kill(&mut self, id: Id<T>) -> bool {
        let Some(place) = self.place_mut(id) else { return false };
        match std::mem::replace(&mut place.content, Content::Empty) {
            Content::Alive(entity) => {
                place.content = Content::Dying(entity);
                self.changed.push(id.index);
                true
            }
            other => {
                place.content = other;
                false
            }
        }
    }

    /// Removes the dead and lets in the new ones. Call it once, at the end of each tick. It costs
    /// nothing if there are none, no matter how many entities there are.
    pub fn clean(&mut self) {
        // In the order of the list, and not in the one things happened.
        self.changed.sort_unstable();
        for index in self.changed.drain(..) {
            let place = &mut self.places[index as usize];
            place.content = match std::mem::replace(&mut place.content, Content::Empty) {
                Content::Dying(_) => {
                    place.generation = place.generation.wrapping_add(1);
                    self.free.push(index);
                    Content::Empty
                }
                Content::Born(entity) => Content::Alive(entity),
                other => other,
            };
        }
    }

    /// `None` if the entity died, or has not been born yet.
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        let place = self.places.get(id.index as usize)?;
        place.content.get().filter(|_| place.generation == id.generation)
    }

    /// `None` if the entity died, or has not been born yet.
    pub fn get_mut(&mut self, id: Id<T>) -> Option<&mut T> {
        self.place_mut(id)?.content.get_mut()
    }

    /// Always in the same order for the same game.
    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        (0..).zip(&self.places).filter_map(|(index, place)| {
            let id = Id { index, generation: place.generation, kind: PhantomData };
            Some((id, place.content.get()?))
        })
    }

    /// Always in the same order for the same game.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Id<T>, &mut T)> {
        (0..).zip(&mut self.places).filter_map(|(index, place)| {
            let id = Id { index, generation: place.generation, kind: PhantomData };
            Some((id, place.content.get_mut()?))
        })
    }

    /// How many exist now. Walks all the places.
    pub fn count(&self) -> usize {
        self.iter().count()
    }

    fn place_mut(&mut self, id: Id<T>) -> Option<&mut Place<T>> {
        self.places.get_mut(id.index as usize).filter(|place| place.generation == id.generation)
    }
}

impl<T> Content<T> {
    fn get(&self) -> Option<&T> {
        match self {
            Self::Alive(entity) | Self::Dying(entity) => Some(entity),
            Self::Empty | Self::Born(_) => None,
        }
    }

    fn get_mut(&mut self) -> Option<&mut T> {
        match self {
            Self::Alive(entity) | Self::Dying(entity) => Some(entity),
            Self::Empty | Self::Born(_) => None,
        }
    }
}

impl<T> Id<T> {
    /// A number to show this entity in development mode. It is used again after it dies.
    pub const fn index(self) -> u32 {
        self.index
    }
}

// By hand, because deriving them would ask the same of `T`, and an `Id` does not contain any.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.index, self.generation) == (other.index, other.generation)
    }
}

impl<T> Eq for Id<T> {}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({}, {})", self.index, self.generation)
    }
}

impl<T> Serialize for Id<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.index, self.generation).serialize(serializer)
    }
}

impl<'de, T> Deserialize<'de> for Id<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (index, generation) = Deserialize::deserialize(deserializer)?;
        Ok(Self { index, generation, kind: PhantomData })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(entities: &Entities<&'static str>) -> Vec<&'static str> {
        entities.iter().map(|(_, name)| *name).collect()
    }

    #[test]
    fn births_and_deaths_wait_until_the_end_of_the_tick() {
        let mut entities = Entities::new();
        let first = entities.spawn("first");
        assert_eq!((entities.get(first), entities.count()), (None, 0));
        entities.clean();
        assert_eq!(entities.get(first), Some(&"first"));

        assert!(entities.kill(first));
        assert!(!entities.kill(first), "it only dies once");
        entities.spawn("second");
        assert_eq!(names(&entities), ["first"]);
        entities.clean();
        assert_eq!(names(&entities), ["second"]);
    }

    #[test]
    fn the_id_of_a_dead_entity_does_not_find_the_one_in_its_place() {
        let mut entities = Entities::new();
        let old = entities.spawn("old");
        entities.clean();
        entities.kill(old);
        entities.clean();
        let new = entities.spawn("new");
        entities.clean();
        assert_eq!(new.index(), old.index());
        assert_ne!(new, old);
        assert_eq!(entities.get(old), None);
        assert_eq!(entities.get_mut(old), None);
        assert!(!entities.kill(old));
        assert_eq!(entities.get(new), Some(&"new"));
    }

    #[test]
    fn the_others_keep_their_order_when_one_dies() {
        let mut entities = Entities::new();
        let ids = ["a", "b", "c"].map(|name| entities.spawn(name));
        entities.clean();
        entities.kill(ids[1]);
        entities.clean();
        assert_eq!(names(&entities), ["a", "c"]);
        entities.spawn("d");
        entities.clean();
        assert_eq!(names(&entities), ["a", "d", "c"]);
    }

    #[test]
    fn those_born_and_dead_in_any_order_leave_the_same_list() {
        let mut entities = Entities::new();
        let ids = [0, 1, 2, 3].map(|number| entities.spawn(number));
        entities.clean();
        entities.kill(ids[3]);
        entities.kill(ids[1]);
        entities.clean();
        assert_eq!(entities.free, [1, 3], "from the first place to the last one");
        assert!(entities.changed.is_empty());
    }

    #[test]
    fn saving_and_opening_gives_the_same() {
        let mut entities: Entities<u8> = Entities::new();
        let dead = entities.spawn(1);
        let alive = entities.spawn(2);
        entities.clean();
        entities.kill(dead);
        entities.clean();
        let json = serde_json::to_string(&(&entities, alive)).expect("save");
        let (opened, id): (Entities<u8>, Id<u8>) = serde_json::from_str(&json).expect("open");
        assert_eq!(opened, entities);
        assert_eq!(opened.get(id), Some(&2));
    }
}
