//! Leaves a game ready to be given to somebody. See [`publish`].
//!
//! - Web: `trunk` builds it, and [`single_page`] puts all of it in one HTML that opens from the disk.
//! - Windows and Linux: cargo runs in a container with an old Linux. A program only opens in systems as
//!   new as the one where it was built, and the container also has the linker for Windows.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

/// Messages for a person: they say what to do.
type Result<T> = std::result::Result<T, String>;

/// Where everything is left, in the folder of the game.
const OUT: &str = "publish";
/// To change it, change also the number of [`IMAGE`]: the old one stays in the computers that have it.
const DOCKERFILE: &str = "\
FROM ubuntu:22.04
RUN apt-get update \\
    && apt-get install -y --no-install-recommends \\
        gcc gcc-mingw-w64-x86-64 libasound2-dev libc6-dev pkg-config \\
    && rm -rf /var/lib/apt/lists/*
";
const IMAGE: &str = "palamedes-publish:1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Web,
    Windows,
    Linux,
}

impl Platform {
    pub const ALL: [Self; 3] = [Self::Web, Self::Windows, Self::Linux];

    pub fn named(name: &str) -> Option<Self> {
        match name {
            "web" => Some(Self::Web),
            "windows" => Some(Self::Windows),
            "linux" => Some(Self::Linux),
            _ => None,
        }
    }

    const fn target(self) -> &'static str {
        match self {
            Self::Web => "wasm32-unknown-unknown",
            Self::Windows => "x86_64-pc-windows-gnu",
            Self::Linux => "x86_64-unknown-linux-gnu",
        }
    }
}

/// Builds the game of `folder` for each platform, without the development tools.
pub fn publish(folder: &Path, platforms: &[Platform]) -> Result<()> {
    let game = Game::find(folder)?;
    let toolchain = PathBuf::from(output("rustc", &["--print", "sysroot"], &game.root)?.trim());
    // Everything that is missing is said before building, which takes minutes.
    check_tools(platforms, &toolchain)?;

    let out = game.root.join(OUT);
    fs::create_dir_all(&out).map_err(|e| cannot("create", &out, &e))?;
    // So that no game has to remember to leave it out of git.
    write(&out.join(".gitignore"), b"*\n")?;
    let mut done = Vec::new();
    for &platform in platforms {
        println!("Building `{}` for {platform:?}...", game.name);
        match platform {
            Platform::Web => done.extend(web(&game, &out)?),
            Platform::Windows | Platform::Linux => {
                done.push(native(&game, platform, &toolchain, &out)?);
            }
        }
    }
    println!("\nReady to be given to somebody:");
    for path in done {
        let size = fs::metadata(&path).map_err(|e| cannot("read", &path, &e))?.len();
        println!("  {}  {:.1} MB", path.display(), size as f64 / 1e6);
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Game {
    root: PathBuf,
    /// Of the package.
    name: String,
    /// Of the program.
    program: String,
    /// The folders with code that are out of the one of the game, such as a copy of the engine.
    outside: Vec<PathBuf>,
}

impl Game {
    fn find(folder: &Path) -> Result<Self> {
        let folder = folder.canonicalize().map_err(|e| cannot("open", folder, &e))?;
        let text = output("cargo", &["metadata", "--format-version", "1"], &folder)?;
        let metadata = serde_json::from_str(&text)
            .map_err(|e| format!("`cargo metadata` answered something unexpected: {e}"))?;
        Self::read(&metadata)
    }

    /// The game is the program that opens a window. Others, such as one that plays matches to balance
    /// the rules, are not published.
    fn read(metadata: &Value) -> Result<Self> {
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let root = PathBuf::from(text(&metadata["workspace_root"]));
        let members = list(&metadata["workspace_members"]);
        let packages = list(&metadata["packages"]);
        let programs: Vec<(String, String)> = packages
            .iter()
            .filter(|package| members.contains(&package["id"]))
            .filter(|package| {
                let needed = list(&package["dependencies"]);
                needed.iter().any(|other| other["name"] == "palamedes-platform")
            })
            .flat_map(|package| {
                let targets = list(&package["targets"]).into_iter();
                let programs =
                    targets.filter(|target| list(&target["kind"]).contains(&Value::from("bin")));
                programs.map(|target| (text(&package["name"]), text(&target["name"])))
            })
            .collect();
        let (name, program) = match &programs[..] {
            [one] => one.clone(),
            [] => {
                return Err(format!(
                    "There is no game in `{}`: no program there uses `palamedes-platform`. Run this \
                     from the folder of the game",
                    root.display()
                ));
            }
            many => {
                let names: Vec<_> = many.iter().map(|(_, program)| program.as_str()).collect();
                return Err(format!(
                    "There are many programs with a window: {}. Leave only one",
                    names.join(", ")
                ));
            }
        };
        let mut outside: Vec<PathBuf> = packages
            .iter()
            .filter(|package| package["source"].is_null())
            .map(|package| PathBuf::from(text(&package["manifest_path"])))
            .filter(|manifest| !manifest.starts_with(&root))
            .filter_map(|manifest| whole_project(&manifest))
            .collect();
        outside.sort();
        outside.dedup();
        Ok(Self { root, name, program, outside })
    }

    /// Apart from the one of every day: the same code is built in another way.
    fn target(&self) -> PathBuf {
        self.root.join("target").join(OUT)
    }
}

/// A crate can take its version from the project around it: the farthest folder with a `Cargo.toml`.
fn whole_project(manifest: &Path) -> Option<PathBuf> {
    let folders = manifest.ancestors().skip(1);
    folders.filter(|folder| folder.join("Cargo.toml").exists()).last().map(Path::to_owned)
}

fn check_tools(platforms: &[Platform], toolchain: &Path) -> Result<()> {
    let mut missing = Vec::new();
    let mut need = |program: &str, args: &[&str], fix: &str| {
        let mut command = Command::new(program);
        let answer = command.args(args).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if !answer.is_ok_and(|status| status.success()) {
            missing.push(format!("- `{program}`: {fix}"));
        }
    };
    if platforms.contains(&Platform::Web) {
        need("trunk", &["--version"], "install it with `cargo install --locked trunk`");
    }
    if platforms.iter().any(|&platform| platform != Platform::Linux) {
        need("zip", &["-v"], "install it with `sudo apt install zip`");
    }
    if platforms.iter().any(|&platform| platform != Platform::Web) {
        // It also fails if it is installed but not running.
        need("docker", &["info"], "install it, open it, and check that `docker info` works");
    }
    if platforms.contains(&Platform::Linux) {
        need("tar", &["--version"], "install it with `sudo apt install tar`");
    }
    for platform in platforms {
        let target = platform.target();
        if !toolchain.join("lib/rustlib").join(target).join("lib").exists() {
            missing.push(format!("- Rust for {platform:?}: run `rustup target add {target}`"));
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!("To publish, this is missing:\n{}\nNothing was built", missing.join("\n")))
}

/// The page to open from the disk, and the files for a site.
fn web(game: &Game, out: &Path) -> Result<[PathBuf; 2]> {
    let dist = game.target().join("web");
    // Relative addresses: sites such as itch.io put the game in any folder.
    let mut trunk = Command::new("trunk");
    trunk.args(["build", "--release", "--public-url", "./", "--dist"]).arg(&dist);
    trunk.env("CARGO_TARGET_DIR", game.target()).env("RUSTFLAGS", without_home());
    // `trunk` only understands `true` and `false` here, and other programs use `1`.
    trunk.env_remove("NO_COLOR");
    run(trunk.current_dir(&game.root), "The web version was not built")?;

    let page = out.join(format!("{}.html", game.name));
    write(&page, single_page(&dist)?.as_bytes())?;
    let site = out.join(format!("{}-web.zip", game.name));
    zip(&dist, ".", &site)?;
    Ok([page, site])
}

/// Browsers do not let a page opened from the disk read other files: all of them go inside.
fn single_page(dist: &Path) -> Result<String> {
    let (mut page, mut code, mut program) = (None, None, None);
    let entries = fs::read_dir(dist).map_err(|e| cannot("open", dist, &e))?;
    for entry in entries {
        let path = entry.map_err(|e| cannot("read", dist, &e))?.path();
        // `trunk` leaves its own notes there.
        if entry_name(&path).starts_with('.') {
            continue;
        }
        let kind = path.extension().and_then(|kind| kind.to_str());
        let slot = match kind {
            Some("html") => Some(&mut page),
            Some("js") => Some(&mut code),
            Some("wasm") => Some(&mut program),
            _ => None,
        };
        let Some(slot @ None) = slot else {
            return Err(format!(
                "`{}` cannot go inside a single page. Join it to the program with `include_bytes!`, \
                 or write it in `index.html`",
                path.display()
            ));
        };
        *slot = Some(fs::read(&path).map_err(|e| cannot("read", &path, &e))?);
    }
    let lost =
        || format!("`trunk` did not leave a page, a script and a program in `{}`", dist.display());
    let (page, code, program) =
        (page.ok_or_else(lost)?, code.ok_or_else(lost)?, program.ok_or_else(lost)?);
    let text = |bytes| String::from_utf8(bytes).map_err(|e| format!("Not a text: {e}"));
    join(&text(page)?, &text(code)?, &program)
}

fn entry_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// `code` is what wasm-bindgen writes to start `program`.
fn join(page: &str, code: &str, program: &[u8]) -> Result<String> {
    let changed = || {
        "`trunk` or `wasm-bindgen` write the page in another way now, and `palamedes publish` does not \
         know it. Use the zip, and tell whoever takes care of the engine"
            .to_owned()
    };
    // A module can only export from its own file. Inside the page, the names are already at hand.
    let mut exports = 0;
    let lines: Vec<&str> = code
        .lines()
        .filter(|line| {
            let is_list = line.starts_with("export {");
            exports += usize::from(is_list);
            !is_list
        })
        .map(|line| line.strip_prefix("export ").unwrap_or(line))
        .collect();
    let is_known = exports == 1
        && lines.iter().any(|line| line.starts_with("async function __wbg_init("))
        && !lines.iter().any(|line| line.starts_with("import ") || line.contains("</script"));
    if !is_known {
        return Err(changed());
    }

    // What starts the game from other files, and the notes to load them earlier.
    let page = without(page, "<script type=\"module\"", "</script>").ok_or_else(changed)?;
    let mut page = page;
    while let Some(shorter) = ["modulepreload", "preload"]
        .into_iter()
        .find_map(|kind| without(&page, &format!("<link rel=\"{kind}\""), ">"))
    {
        page = shorter;
    }
    let (start, end) = page.rsplit_once("</body>").ok_or_else(changed)?;
    Ok(format!(
        "{start}<script type=\"module\">\n{}\nconst program = Uint8Array.from(atob(\"{}\"), (letter) => \
         letter.charCodeAt(0));\nawait __wbg_init({{ module_or_path: program }});\n</script></body>{end}",
        lines.join("\n"),
        base64(program)
    ))
}

/// The text without the first part that goes from `start` to `end`. `None` if there is not one.
fn without(text: &str, start: &str, end: &str) -> Option<String> {
    let from = text.find(start)?;
    let to = from + text[from..].find(end)? + end.len();
    Some(format!("{}{}", &text[..from], &text[to..]))
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let byte = |index: usize| u32::from(three.get(index).copied().unwrap_or(0));
        let joined = byte(0) << 16 | byte(1) << 8 | byte(2);
        for index in 0..4 {
            let letter = LETTERS[(joined >> (18 - 6 * index) & 63) as usize];
            text.push(if index <= three.len() { char::from(letter) } else { '=' });
        }
    }
    text
}

fn native(game: &Game, platform: Platform, toolchain: &Path, out: &Path) -> Result<PathBuf> {
    make_image()?;
    let build = "The program was not built";
    // Here, because the container has no network nor the keys of a private engine.
    run(Command::new("cargo").arg("fetch").current_dir(&game.root), build)?;
    run(&mut container(game, platform, toolchain)?, build)?;

    let is_windows = platform == Platform::Windows;
    let built = game.target().join(platform.target()).join("release");
    let file = |name: &str| if is_windows { format!("{name}.exe") } else { name.to_owned() };
    // In a folder, to not leave loose files where it is opened.
    let staging = game.target().join("staging").join(platform.target());
    let folder = staging.join(&game.name);
    fs::create_dir_all(&folder).map_err(|e| cannot("create", &folder, &e))?;
    let (from, to) = (built.join(file(&game.program)), folder.join(file(&game.name)));
    fs::copy(&from, &to).map_err(|e| cannot("copy", &from, &e))?;

    if is_windows {
        let archive = out.join(format!("{}-windows.zip", game.name));
        zip(&staging, &game.name, &archive)?;
        return Ok(archive);
    }
    let archive = out.join(format!("{}-linux.tar.gz", game.name));
    // Without the name of whoever builds it. It keeps the permission to run, that a zip can lose.
    let mut tar = Command::new("tar");
    tar.args(["--owner=0", "--group=0", "-czf"]).arg(&archive).arg("-C").arg(&staging);
    run(tar.arg(&game.name), "The program was not packed")?;
    Ok(archive)
}

fn make_image() -> Result<()> {
    let mut inspect = Command::new("docker");
    inspect.args(["image", "inspect", IMAGE]).stdout(Stdio::null()).stderr(Stdio::null());
    if inspect.status().is_ok_and(|status| status.success()) {
        return Ok(());
    }
    println!("Preparing the container, only this time...");
    let mut build = Command::new("docker");
    let mut child = build
        .args(["build", "-t", IMAGE, "-"])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run `docker`: {e}"))?;
    if let Some(mut input) = child.stdin.take() {
        std::io::Write::write_all(&mut input, DOCKERFILE.as_bytes())
            .map_err(|e| format!("Cannot talk to `docker`: {e}"))?;
    }
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        _ => Err("The container was not prepared. What `docker` says is above".into()),
    }
}

/// Cargo and Rust are the ones of this computer. Everything keeps its place, for the absolute addresses
/// that a game may have, and only the results can be written.
fn container(game: &Game, platform: Platform, toolchain: &Path) -> Result<Command> {
    let home = cargo_home()?;
    let target = game.target();
    fs::create_dir_all(&target).map_err(|e| cannot("create", &target, &e))?;
    let mut docker = Command::new("docker");
    docker.args(["run", "--rm", "--network", "none", "--cap-drop", "ALL"]);
    let owner = owner(&game.root)?;
    if let Some((user, group)) = owner {
        docker.args(["--user", &format!("{user}:{group}")]);
    }
    // Cargo writes some notes there. The credentials of the real one stay out.
    let (user, group) = owner.unwrap_or_default();
    docker.args(["--tmpfs", &format!("{}:uid={user},gid={group}", home.display())]);
    let mut mount = |path: &Path, mode: &str| {
        docker.args(["-v", &format!("{0}:{0}:{mode}", path.display())]);
    };
    for path in [home.join("registry"), home.join("git")] {
        if path.exists() {
            mount(&path, "ro");
        }
    }
    mount(toolchain, "ro");
    mount(&game.root, "ro");
    game.outside.iter().for_each(|path| mount(path, "ro"));
    mount(&target, "rw");

    let mut flags = without_home();
    if platform == Platform::Windows {
        // Without the black window of the console.
        flags.push_str(" -Clink-arg=-mwindows");
    }
    let path = format!("PATH={}/bin:/usr/bin:/bin", toolchain.display());
    docker.args(["-e", &path, "-e", "HOME=/tmp", "-e", "CARGO_PROFILE_RELEASE_STRIP=true"]);
    docker.args(["-e", &format!("CARGO_HOME={}", home.display())]);
    docker.args(["-e", &format!("CARGO_TARGET_DIR={}", target.display())]);
    docker.args(["-e", &format!("RUSTFLAGS={flags}")]);
    docker.arg("-w").arg(&game.root).arg(IMAGE);
    docker.args(["cargo", "build", "--release", "--offline", "--target", platform.target()]);
    docker.args(["--package", &game.name, "--bin", &game.program]);
    Ok(docker)
}

/// To not leave the results in the name of the administrator.
#[cfg(unix)]
fn owner(path: &Path) -> Result<Option<(u32, u32)>> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::metadata(path).map_err(|e| cannot("read", path, &e))?;
    Ok(Some((metadata.uid(), metadata.gid())))
}

#[cfg(not(unix))]
fn owner(_: &Path) -> Result<Option<(u32, u32)>> {
    Ok(None)
}

fn cargo_home() -> Result<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")))
        .ok_or_else(|| "Cannot find the folder of cargo. Set `CARGO_HOME`".into())
}

/// The messages of a program have the paths of the code, and those have the name of whoever builds it.
fn without_home() -> String {
    std::env::home_dir()
        .map_or_else(String::new, |home| format!("--remap-path-prefix={}=home", home.display()))
}

/// `what` is inside `folder`. Without the hidden files.
fn zip(folder: &Path, what: &str, archive: &Path) -> Result<()> {
    if archive.exists() {
        // Otherwise the old files stay inside.
        fs::remove_file(archive).map_err(|e| cannot("replace", archive, &e))?;
    }
    let mut zip = Command::new("zip");
    zip.args(["-q", "-X", "-r"]).arg(archive).arg(what).args(["-x", ".*"]).current_dir(folder);
    run(&mut zip, "The files were not packed")
}

/// Shows what the program says. `failure` is what did not happen if it goes wrong.
fn run(command: &mut Command, failure: &str) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("{failure}. What `{program}` says is above")),
        Err(e) => Err(format!("{failure}: cannot run `{program}`: {e}")),
    }
}

fn output(program: &str, args: &[&str], folder: &Path) -> Result<String> {
    let mut command = Command::new(program);
    let output = command.args(args).current_dir(folder).output();
    let output = output.map_err(|e| format!("Cannot run `{program}`: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    String::from_utf8(output.stdout).map_err(|e| format!("`{program}` did not answer a text: {e}"))
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|e| cannot("write", path, &e))
}

fn cannot(what: &str, path: &Path, cause: &std::io::Error) -> String {
    format!("Cannot {what} `{}`: {cause}", path.display())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PAGE: &str = "<html><head><title>x</title><link rel=\"modulepreload\" href=\"./a.js\">\
        <link rel=\"preload\" href=\"./a.wasm\" as=\"fetch\"></head><body>\n<script type=\"module\">\n\
        import init from './a.js';\n</script></body></html>";
    const CODE: &str = "export class Thing {}\nasync function __wbg_init(a) {}\n\
        export { initSync, __wbg_init as default };\n";

    fn package(name: &str, needs: &str, programs: &[&str]) -> Value {
        let targets: Vec<_> =
            programs.iter().map(|name| json!({ "name": name, "kind": ["bin"] })).collect();
        json!({
            "id": name, "name": name, "source": null, "targets": targets,
            "manifest_path": format!("/game/{name}/Cargo.toml"),
            "dependencies": [{ "name": needs }],
        })
    }

    fn metadata(packages: &[Value]) -> Value {
        let ids: Vec<_> = packages.iter().map(|package| package["id"].clone()).collect();
        json!({ "workspace_root": "/game", "workspace_members": ids, "packages": packages })
    }

    #[test]
    fn the_game_is_the_program_with_a_window() {
        let balance = package("balance", "palamedes-core", &["balance"]);
        let game = package("ludo", "palamedes-platform", &["ludo"]);
        let found = Game::read(&metadata(&[balance.clone(), game.clone()])).expect("a game");
        assert_eq!((found.name.as_str(), found.program.as_str()), ("ludo", "ludo"));
        assert!(found.outside.is_empty());

        let none = Game::read(&metadata(&[balance])).expect_err("no window");
        assert!(none.contains("from the folder of the game"), "{none}");
        let other = package("chess", "palamedes-platform", &["chess"]);
        let many = Game::read(&metadata(&[game, other])).expect_err("two windows");
        assert!(many.contains("ludo, chess"), "{many}");
    }

    #[test]
    fn a_copy_of_the_engine_is_taken_whole() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let root = whole_project(&manifest).expect("this project");
        assert!(root.join("crates/palamedes-core").exists(), "{}", root.display());
    }

    #[test]
    fn a_single_page_needs_no_other_file() {
        let page = join(PAGE, CODE, b"\0asm").expect("a page");
        for left in ["./a.js", "./a.wasm", "export ", "import "] {
            assert!(!page.contains(left), "`{left}` in {page}");
        }
        assert!(page.contains("class Thing {}") && page.contains("atob(\"AGFzbQ==\")"), "{page}");
        assert!(page.ends_with("</script></body></html>"), "{page}");
    }

    #[test]
    fn the_notes_of_trunk_are_skipped_and_other_files_are_an_error() {
        let dist = std::env::temp_dir().join(format!("palamedes-publish-{}", std::process::id()));
        fs::create_dir_all(&dist).expect("a folder");
        let files: [(&str, &[u8]); 4] = [
            ("index.html", PAGE.as_bytes()),
            ("a.js", CODE.as_bytes()),
            ("a.wasm", b"\0asm"),
            (".trunk-lock", b""),
        ];
        for (name, bytes) in files {
            fs::write(dist.join(name), bytes).expect("written");
        }
        assert!(single_page(&dist).is_ok());
        fs::write(dist.join("music.ogg"), "").expect("written");
        let error = single_page(&dist).expect_err("it would be lost");
        assert!(error.contains("music.ogg") && error.contains("include_bytes!"), "{error}");
        fs::remove_dir_all(dist).expect("removed");
    }

    #[test]
    fn a_page_that_it_does_not_understand_is_an_error() {
        let imports = format!("import {{ a }} from './snippets/a.js';\n{CODE}");
        for (page, code) in [(PAGE, "nothing"), (PAGE, &imports), ("<body></body>", CODE)] {
            let error = join(page, code, &[]).expect_err("not known");
            assert!(error.contains("Use the zip"), "{error}");
        }
    }

    #[test]
    fn base64_is_the_one_of_the_standard() {
        for (bytes, text) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")]
        {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[255, 239, 190]), "/+++");
    }

    #[test]
    fn everything_that_is_missing_is_said_together() {
        let nowhere = Path::new("/nowhere");
        let error = check_tools(&[Platform::Web, Platform::Linux], nowhere).expect_err("missing");
        for target in ["wasm32-unknown-unknown", "x86_64-unknown-linux-gnu"] {
            assert!(error.contains(&format!("rustup target add {target}")), "{error}");
        }
        assert!(!error.contains("windows") && error.contains("Nothing was built"), "{error}");
    }
}
