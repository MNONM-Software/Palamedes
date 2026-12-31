//! The `palamedes` program. See [`HELP`].

mod client;
mod mcp;
mod new;
mod project;
mod publish;
mod server;

use std::io::ErrorKind;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use palamedes_dev::protocol::ADDRESS;
use project::Project;
use publish::Platform;
use tokio::net::TcpListener;

const HELP: &str = "\
Usage:
  palamedes new my-game
                    Creates a small game that already runs, in the folder `my-game`. With
                    `--engine ../Palamedes` it uses that copy of the engine, and not a version

From the folder of the game:
  palamedes dev     Joins the running game with its files and with the agent. Leave it open
  palamedes mcp     For the agent, which runs it by itself. Starts `palamedes dev` if needed
  palamedes check   Checks that the pinned values were not changed
  palamedes publish
                    Leaves in `publish` the game to give to somebody: a page that opens with a
                    double click, a zip for sites such as itch.io, and the programs for Windows and
                    Linux. With `web`, `windows` or `linux` after it, only that one";

/// How long a server that was started by an agent waits without anybody connected.
const IDLE_LIMIT: Duration = Duration::from_secs(60);

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(cause) => {
            eprintln!("{cause}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["new", name] => return new::create(Path::new("."), name, None),
        ["new", name, "--engine", engine] => {
            return new::create(Path::new("."), name, Some(Path::new(engine)));
        }
        ["publish"] => return publish::publish(Path::new("."), &Platform::ALL),
        ["publish", name] => {
            let platform = Platform::named(name).ok_or(HELP)?;
            return publish::publish(Path::new("."), &[platform]);
        }
        _ => {}
    }
    let project = Project::new(Path::new("."))?;
    match args {
        ["dev"] => dev(project, None).await,
        ["dev", "--background"] => dev(project, Some(IDLE_LIMIT)).await,
        ["mcp"] => mcp::run(project.root()).await,
        ["check"] => {
            println!("{} pinned values, all in place", project.check()?);
            Ok(())
        }
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

async fn dev(project: Project, idle_limit: Option<Duration>) -> Result<(), String> {
    let listener = match TcpListener::bind(ADDRESS).await {
        Ok(listener) => listener,
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            return match client::is_running(project.root())? {
                true => {
                    println!("`palamedes` was already running for this folder. Nothing to do");
                    Ok(())
                }
                false => Err(format!("Another program uses {ADDRESS}. Close it and try again")),
            };
        }
        Err(e) => return Err(format!("Cannot listen at {ADDRESS}: {e}")),
    };
    println!("Ready for the game in `{}`. Ctrl+C to close", project.root().display());
    server::serve(listener, project, idle_limit).await.map_err(|e| e.to_string())
}
