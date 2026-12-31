//! Finds movements that should have been a teleport.

use serde_json::Value;

/// World units in a single tick. Something this fast crosses the screen in a fifth of a second.
const MAX_STEP: f64 = 48.0;

/// The first `Interpolated` position that moved too far in the last tick: its path and distance.
/// `teleport_to` leaves both values equal, so it is never reported.
pub(crate) fn find(state: &Value) -> Option<(String, f64)> {
    let children: Vec<(String, &Value)> = match state {
        Value::Object(fields) => {
            if let Some(distance) = step(state).filter(|distance| *distance > MAX_STEP) {
                return Some((String::new(), distance));
            }
            fields.iter().map(|(name, value)| (name.clone(), value)).collect()
        }
        Value::Array(items) => {
            items.iter().enumerate().map(|(index, value)| (index.to_string(), value)).collect()
        }
        _ => return None,
    };
    children.into_iter().find_map(|(name, value)| {
        find(value).map(|(path, distance)| (format!("/{name}{path}"), distance))
    })
}

/// How far an `Interpolated<Vec2>` moved. `None` for any other data.
fn step(value: &Value) -> Option<f64> {
    let point = |name| match value.get(name)?.as_array()?.as_slice() {
        [x, y] => Some((x.as_f64()?, y.as_f64()?)),
        _ => None,
    };
    let (from, to) = (point("previous")?, point("current")?);
    Some((to.0 - from.0).hypot(to.1 - from.1))
}

#[cfg(test)]
mod tests {
    use palamedes_core::{Interpolated, Vec2};
    use serde_json::json;

    use super::*;

    #[test]
    fn only_long_movements_are_reported() {
        let mut position = Interpolated::new(Vec2::ZERO);
        position.move_to(Vec2::new(5.0, 0.0));
        assert_eq!(find(&json!({ "walkers": [{ "position": position }] })), None);

        position.move_to(Vec2::new(300.0, 400.0));
        let found = find(&json!({ "walkers": [{ "life": 3 }, { "position": position }] }));
        assert_eq!(found, Some(("/walkers/1/position".into(), 500.0)));

        position.teleport_to(Vec2::new(-900.0, 0.0));
        assert_eq!(find(&json!({ "position": position })), None);
    }
}
