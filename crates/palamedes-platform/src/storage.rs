//! Texts that stay after the game is closed, such as a saved game.

use crate::PlatformError;
#[cfg(target_arch = "wasm32")]
use crate::packing::{pack, unpack};

/// Where a game keeps its texts: a folder of the user on PC, and the storage of the browser on web.
///
/// A browser gives some 5 million letters to each site, for everything that it keeps. Texts are packed there:
/// one of JSON takes some seventeen times less.
#[derive(Clone, Debug)]
pub struct Storage {
    #[cfg(not(target_arch = "wasm32"))]
    folder: Option<std::path::PathBuf>,
    #[cfg(target_arch = "wasm32")]
    game: String,
}

impl Storage {
    /// `game` separates its texts from the ones of other games. Like the names, it has only letters without
    /// accents, numbers, `-` and `_`.
    pub fn new(game: &str) -> Result<Self, PlatformError> {
        check(game)?;
        #[cfg(not(target_arch = "wasm32"))]
        return Ok(Self { folder: data_folder().map(|folder| folder.join(game)) });
        #[cfg(target_arch = "wasm32")]
        return Ok(Self { game: game.to_owned() });
    }

    /// Replaces what was there with that name.
    pub fn save(&self, name: &str, text: &str) -> Result<(), PlatformError> {
        check(name)?;
        self.write(name, text).map_err(|cause| error(name, cause))
    }

    /// `None` if nothing was saved with that name.
    pub fn load(&self, name: &str) -> Result<Option<String>, PlatformError> {
        check(name)?;
        self.read(name).map_err(|cause| error(name, cause))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Storage {
    fn path(&self, name: &str) -> Result<std::path::PathBuf, String> {
        let folder = self.folder.as_ref();
        let folder = folder.ok_or("this computer does not say where its user is. Set HOME")?;
        Ok(folder.join(name))
    }

    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let path = self.path(name)?;
        let explain =
            |cause| format!("{cause}. Check the space and the permissions of `{}`", path.display());
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(explain)?;
        }
        // First on the side: if the computer is turned off in the middle, the old one is still there.
        let new = path.with_extension("new");
        std::fs::write(&new, text).map_err(explain)?;
        std::fs::rename(&new, &path).map_err(explain)
    }

    fn read(&self, name: &str) -> Result<Option<String>, String> {
        let path = self.path(name)?;
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(cause) => Err(format!("{cause}. Check `{}`", path.display())),
        }
    }
}

/// Where each system asks programs to keep their data.
#[cfg(not(target_arch = "wasm32"))]
fn data_folder() -> Option<std::path::PathBuf> {
    let folder = |name: &str| {
        std::env::var_os(name).filter(|value| !value.is_empty()).map(std::path::PathBuf::from)
    };
    if cfg!(target_os = "windows") {
        folder("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(folder("HOME")?.join("Library/Application Support"))
    } else {
        folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))
    }
}

#[cfg(target_arch = "wasm32")]
impl Storage {
    fn key(&self, name: &str) -> String {
        format!("{}/{name}", self.game)
    }

    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let packed = pack(text);
        browser()?.set_item(&self.key(name), &packed).map_err(|_| {
            let letters = packed.encode_utf16().count();
            format!("the browser has no room for {letters} letters, or does not let it")
        })
    }

    fn read(&self, name: &str) -> Result<Option<String>, String> {
        let found = browser()?.get_item(&self.key(name));
        let Some(text) = found.map_err(|_| "the browser does not let it".to_owned())? else {
            return Ok(None);
        };
        let damaged = || "what the browser kept is damaged. Save it again".to_owned();
        unpack(text).map(Some).ok_or_else(damaged)
    }
}

#[cfg(target_arch = "wasm32")]
fn browser() -> Result<web_sys::Storage, String> {
    let storage = web_sys::window().and_then(|window| window.local_storage().ok().flatten());
    storage.ok_or_else(|| "the browser does not let this page keep anything".to_owned())
}

/// A name is never a path to somewhere else.
fn check(name: &str) -> Result<(), PlatformError> {
    let is_valid = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    if name.is_empty() || !name.chars().all(is_valid) {
        let cause = "a name has only letters without accents, numbers, `-` and `_`";
        return Err(error(name, cause.to_owned()));
    }
    Ok(())
}

fn error(name: &str, cause: String) -> PlatformError {
    PlatformError::Storage { name: name.to_owned(), cause }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_there_for_the_next_game() {
        let folder = std::env::temp_dir().join(format!("palamedes-storage-{}", std::process::id()));
        let storage = Storage { folder: Some(folder.join("game")) };
        assert_eq!(storage.load("town").expect("readable"), None);
        for text in ["first", "ñandú"] {
            storage.save("town", text).expect("writable");
            assert_eq!(storage.load("town").expect("readable").as_deref(), Some(text));
        }
        assert_eq!(std::fs::read_dir(folder.join("game")).expect("a folder").count(), 1);
        std::fs::remove_dir_all(folder).expect("it was made here");
    }

    #[test]
    fn a_name_cannot_go_to_another_folder() {
        for name in ["", "../town", "a/b", "town.json", "C:"] {
            assert!(Storage::new(name).is_err(), "{name}");
            let storage = Storage::new("palamedes-test").expect("a good name");
            assert!(storage.load(name).is_err() && storage.save(name, "").is_err(), "{name}");
        }
    }
}
