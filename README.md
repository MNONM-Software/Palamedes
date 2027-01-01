<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.png">
    <img src="docs/img/logo-light.png" alt="Palamedes in profile, holding a die" width="320">
  </picture>
</p>

<h1 align="center">Palamedes</h1>

<p align="center"><b>English</b> · <a href="#español">Español</a></p>

A game engine written in Rust, for PC and web, designed so that an AI agent develops the games while a human designs
and judges them.

> **Status:** in development, and made for our own games. You can use it, but with no support and no promise of
> stability: the API changes between versions. Every change, and how to migrate, is in the [changelog](CHANGELOG.md).

Palamedes was a Greek hero of the Trojan War, famous for his wit more than for his strength. Tradition credits him with
inventing dice and board games, and in some versions several letters of the alphabet too. It is said that he dedicated
his dice in the temple of Tyche, the goddess of fortune, in Argos.

This engine does the same: it is not a game, it is where games come from. Its symbol is a die: one face is a square,
the whole die is a cube, and the engine follows that same path, from 2D to 3D.

*First the die, then the game.*

## Getting started

### 1. Install what it needs

**Linux** (Debian and Ubuntu; other distributions have equivalent packages)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo apt install build-essential pkg-config libasound2-dev mesa-vulkan-drivers
```

`libasound2-dev` is for the sound. `mesa-vulkan-drivers` provides Vulkan, even without a graphics card.

**Windows** (10 or 11)

1. Install Rust with the installer from [rustup.rs](https://rustup.rs). If it says that the Visual Studio C++ tools are
   missing, accept installing them: Rust needs their linker.
   [More about this step](https://rust-lang.github.io/rustup/installation/windows-msvc.html).
2. Install [Git](https://git-scm.com/downloads/win).
3. Open a new PowerShell, so that it finds `cargo` and `git`.

It uses the graphics driver that Windows already has, so there is nothing else to install.

**For the browser**, on both systems:

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

### 2. Run the examples

The commands are the same in a Linux terminal and in PowerShell. The first build takes a few minutes.

```bash
git clone https://github.com/MNONM-Software/Palamedes.git
cd Palamedes
cargo run -p examples --bin character
```

| Command | What it shows |
|---|---|
| `cargo run -p examples --bin clear_color` | An empty window |
| `cargo run -p examples --bin sprite` | An enlarged sprite |
| `cargo run -p examples --bin character` | A character that moves with WASD |
| `cargo run -p examples --features dev --bin character` | The same, with the development tools |
| `cargo run -p examples --bin text` | Texts |
| `cargo run -p examples --bin lights` | Lights |
| `cargo run -p examples --bin layers` | The same, with more images than one texture can hold |
| `cargo run --release -p examples --bin many_sprites` | 10,000 sprites |
| `cargo run -p examples --bin sprite -- --capture out.png` | An image, without opening a window |

In the browser, from the `examples` folder:

```bash
cd examples
trunk serve --open               # or `trunk serve sprite.html --open` for another example
```

`tools/check_web.sh` checks that the browser looks the same as the PC. It is a Bash script and needs Chrome.

## Create a game

```bash
cargo install --git https://github.com/MNONM-Software/Palamedes.git --tag v0.21.0 palamedes-cli
palamedes new my-game
cd my-game
cargo run --features dev
```

It creates somebody who walks and collects coins, to be replaced with your game. `--engine ../Palamedes` uses a local
copy of the engine.

If you only have an idea, the optional skill in `agent/skills/new-game` interviews you and writes the documents of the
game. It is in Spanish.

## Publish a game

From the folder of the game:

```bash
palamedes publish                # or only one: `palamedes publish web`, `windows` or `linux`
```

It leaves in `publish/` everything you need to give the game to somebody, without the development tools:

| File | What it is for |
|---|---|
| `my-game.html` | Opens with a double click, on any system |
| `my-game-web.zip` | Upload it to a site such as itch.io |
| `my-game-windows.zip` | Unzip it and open the `.exe` |
| `my-game-linux.tar.gz` | Extract it and run it. Ubuntu 22.04 or equivalent, and newer (glibc 2.35) |

- It needs `zip`, `trunk` for the web, and Docker for Windows and Linux. If something is missing, it says how to
  install it. The first time it prepares a container, which takes a few more minutes.
- **On Windows, run it inside [WSL 2](https://learn.microsoft.com/windows/wsl/install)**, with Rust installed there by
  following the Linux steps. It does not work from PowerShell yet, although the game itself does.
- The `.exe` is not signed, so Windows warns that it does not know the publisher.

## Develop with an agent

```bash
cargo run -p palamedes-cli -- dev      # in one terminal, and leave it open
cargo run -p examples --features dev --bin character
```

The first command saves values and marks from the running game, and connects it to Claude Code. If Claude Code is open
in this folder you can skip it: `.mcp.json` starts it. The key to the left of the 1 opens the tools.

## Documents

They are in Spanish:
- [GENESIS.md](GENESIS.md): decisions, architecture and milestones.
- [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md): how the engine behaves inside.
- [DECISIONES.md](DECISIONES.md) and [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. Two things are not included:
- **The logo** (`docs/img/`) is the identity of the project. All rights reserved.
- **The Jersey 10 font**, which comes with the engine, is by The Soft Type Project Authors and has the
  [SIL Open Font License 1.1](crates/palamedes-render/assets/Jersey-OFL.txt).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Palamedes shall be
dual licensed as above, without any additional terms or conditions.

---

## Español

Motor de videojuegos en Rust, para PC y web, pensado para que un agente de IA desarrolle los juegos y un humano los
diseñe y los juzgue. Está en desarrollo y hecho para nuestros juegos: se puede usar, pero sin soporte ni promesa de
estabilidad.

### Instalar

**Linux** (Debian y Ubuntu)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo apt install build-essential pkg-config libasound2-dev mesa-vulkan-drivers
```

**Windows** (10 u 11)

1. Instalar Rust con el instalador de [rustup.rs](https://rustup.rs). Si avisa que faltan las herramientas de C++ de
   Visual Studio, aceptar que las instale.
2. Instalar [Git](https://git-scm.com/downloads/win).
3. Abrir una PowerShell nueva, para que encuentre `cargo` y `git`.

**Para el navegador**, en los dos sistemas:

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

### Probarlo

Los comandos son iguales en Linux y en PowerShell. La primera compilación tarda unos minutos.

```bash
git clone https://github.com/MNONM-Software/Palamedes.git
cd Palamedes
cargo run -p examples --bin character      # un personaje que se mueve con WASD
cd examples
trunk serve --open                         # en el navegador
```

Los demás ejemplos están en [la tabla de arriba](#2-run-the-examples).

### Crear y publicar un juego

```bash
cargo install --git https://github.com/MNONM-Software/Palamedes.git --tag v0.21.0 palamedes-cli
palamedes new mi-juego
cd mi-juego
cargo run --features dev                   # la tecla a la izquierda del 1 abre las herramientas
palamedes publish                          # deja en `publish/` las versiones web, Windows y Linux
```

`palamedes publish` necesita `zip`, `trunk` y Docker. **En Windows hay que correrlo dentro de
[WSL 2](https://learn.microsoft.com/es-es/windows/wsl/install)**, con Rust instalado ahí siguiendo los pasos de Linux:
desde PowerShell todavía no funciona.

### Licencia

[MIT](LICENSE-MIT) o [Apache 2.0](LICENSE-APACHE), a elección. El logo queda afuera, con sus derechos reservados, y la
tipografía Jersey 10 tiene [su propia licencia](crates/palamedes-render/assets/Jersey-OFL.txt).
