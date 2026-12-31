//! Creates a game from `templates/game`, that travels inside the program.

use std::fs;
use std::path::Path;

const REPOSITORY: &str = "https://github.com/MNONM-Software/Palamedes.git";
/// What the template calls itself.
const NAME: &str = "my-game";
const CRATE: &str = "my_game";

macro_rules! template {
    ($($to:literal: $from:literal),* $(,)?) => {
        [$(($to, include_bytes!(concat!("../../../", $from)).as_slice())),*]
    };
}

/// Where each file goes, and what it has.
const FILES: [(&str, &[u8]); 18] = template! {
    // With other names in the template: otherwise cargo, git and Claude Code would use them there.
    "Cargo.toml": "templates/game/Cargo.template.toml",
    "app/Cargo.toml": "templates/game/app/Cargo.template.toml",
    "sim/Cargo.toml": "templates/game/sim/Cargo.template.toml",
    ".gitignore": "templates/game/gitignore",
    ".mcp.json": "templates/game/mcp.json",
    "CLAUDE.md": "templates/game/CLAUDE.md",
    "Trunk.toml": "templates/game/Trunk.toml",
    "rustfmt.toml": "templates/game/rustfmt.toml",
    "app/src/main.rs": "templates/game/app/src/main.rs",
    "app/src/shapes.rs": "templates/game/app/src/shapes.rs",
    "app/src/view.rs": "templates/game/app/src/view.rs",
    "assets/CREDITOS.md": "templates/game/assets/CREDITOS.md",
    "assets/data/tuning.json": "templates/game/assets/data/tuning.json",
    "assets/sounds/coin.wav": "templates/game/assets/sounds/coin.wav",
    "docs/PALAMEDES.md": "agent/PALAMEDES.md",
    "sim/src/lib.rs": "templates/game/sim/src/lib.rs",
    "sim/src/tests.rs": "templates/game/sim/src/tests.rs",
    "web/index.html": "templates/game/web/index.html",
};

/// Creates the folder `name` inside `parent`. If it exists, it keeps what it has: a game can start with
/// its design documents. `engine` is the folder of a copy of Palamedes; without one, the game uses
/// the version of this program.
pub fn create(parent: &Path, name: &str, engine: Option<&Path>) -> Result<(), String> {
    check(name)?;
    let source = match engine {
        None => format!("git = \"{REPOSITORY}\", tag = \"v{}\"", env!("CARGO_PKG_VERSION")),
        Some(engine) => {
            let crates = engine.join("crates");
            let crates = crates.canonicalize().map_err(|e| {
                format!("There is no copy of Palamedes in `{}`: {e}", engine.display())
            })?;
            format!("path = {:?}", crates.join("ENGINE").display().to_string())
        }
    };
    let root = parent.join(name);
    let repeated: Vec<_> =
        FILES.iter().map(|(path, _)| *path).filter(|path| root.join(path).exists()).collect();
    if !repeated.is_empty() {
        return Err(format!(
            "`{}` already has {}. Choose another name, or move them. Nothing was written",
            root.display(),
            repeated.join(", ")
        ));
    }
    for (path, bytes) in FILES {
        let path = root.join(path);
        let write = |bytes: &[u8]| {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(&path, bytes)
        };
        let written = match std::str::from_utf8(bytes) {
            Ok(text) => write(fill(text, name, &source).as_bytes()),
            Err(_) => write(bytes),
        };
        written.map_err(|e| format!("Cannot write `{}`: {e}", path.display()))?;
    }
    println!(
        "The game is in the folder `{name}`. To play it:\n  cd {name}\n  cargo run --features dev"
    );
    Ok(())
}

/// The names that cargo accepts, without the ones that only cause trouble.
fn check(name: &str) -> Result<(), String> {
    let is_valid = name.starts_with(|first: char| first.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.ends_with('-')
        && !name.contains("--");
    let is_taken = ["build", "core", "deps", "examples", "std", "test"].contains(&name)
        || name.starts_with("palamedes");
    match (is_valid, is_taken) {
        (true, false) => Ok(()),
        (true, true) => {
            Err(format!("`{name}` is a name of Rust or of the engine. Try another one"))
        }
        (false, _) => Err(format!(
            "`{name}` cannot be the name of a game. Use lowercase letters, numbers and single \
             hyphens, starting with a letter, such as `haunted-mail`"
        )),
    }
}

/// `source` says where the engine is, with `ENGINE` in the place of each crate if it needs it.
fn fill(text: &str, name: &str, source: &str) -> String {
    let mut text = text.replace(NAME, name).replace(CRATE, &name.replace('-', "_"));
    for part in ["palamedes-core", "palamedes-platform", "palamedes-render"] {
        text = text.replace(&format!("ENGINE/{part}"), &source.replace("ENGINE", part));
    }
    text
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// An empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("palamedes-new-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temporary folder");
        path
    }

    fn files_in(folder: &Path) -> Vec<PathBuf> {
        let entries =
            fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("entry").path());
        entries.flat_map(|path| if path.is_dir() { files_in(&path) } else { vec![path] }).collect()
    }

    #[test]
    fn every_file_of_the_template_travels() {
        let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/game");
        // The guide comes from another folder.
        assert_eq!(files_in(&template).len(), FILES.len() - 1);
    }

    #[test]
    fn a_game_has_its_name_everywhere_and_its_version() {
        let parent = folder("name");
        create(&parent, "haunted-mail-2", None).expect("created");
        let root = parent.join("haunted-mail-2");
        assert_eq!(files_in(&root).len(), FILES.len());
        for path in files_in(&root) {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            for left in [NAME, CRATE, "ENGINE"] {
                assert!(!text.contains(left), "`{left}` in {}", path.display());
            }
        }
        let read = |path: &str| fs::read_to_string(root.join(path)).expect("a text");
        let tag = concat!("tag = \"v", env!("CARGO_PKG_VERSION"), "\"");
        assert_eq!(read("Cargo.toml").matches(tag).count(), 3);
        assert!(read("app/src/main.rs").contains("use haunted_mail_2_sim::"));
        fs::remove_dir_all(parent).expect("removed");
    }

    #[test]
    fn it_keeps_the_documents_and_never_writes_over_a_file() {
        let parent = folder("keeps");
        let root = parent.join("bakery");
        fs::create_dir_all(&root).expect("a folder");
        fs::write(root.join("DISENO.md"), "the idea").expect("written");
        create(&parent, "bakery", None).expect("created");
        fs::write(root.join("CLAUDE.md"), "mine").expect("written");
        let error = create(&parent, "bakery", None).expect_err("it exists");
        assert!(error.contains("CLAUDE.md") && error.contains("Nothing was written"), "{error}");
        for (path, text) in [("DISENO.md", "the idea"), ("CLAUDE.md", "mine")] {
            assert_eq!(fs::read_to_string(root.join(path)).expect("a text"), text);
        }
        fs::remove_dir_all(parent).expect("removed");
    }

    #[test]
    fn a_wrong_name_or_engine_writes_nothing() {
        let parent = folder("wrong");
        for name in
            ["", "My-Game", "2d", "a b", "../out", "a--b", "a-", "ñandu", "test", "palamedes"]
        {
            assert!(create(&parent, name, None).is_err(), "{name}");
        }
        assert!(create(&parent, "bakery", Some(&parent.join("nowhere"))).is_err());
        assert_eq!(fs::read_dir(&parent).expect("a folder").count(), 0);
        fs::remove_dir_all(parent).expect("removed");
    }
}
