<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.png">
    <img src="docs/img/logo-light.png" alt="Palamedes, de perfil, con un dado en la mano" width="320">
  </picture>
</p>

<h1 align="center">Palamedes</h1>

Motor de videojuegos propio en Rust, para PC y web, pensado para que un agente desarrolle juegos con
un humano que diseña y juzga.

> **Estado:** en desarrollo, y hecho para los juegos propios. Se puede usar, pero sin soporte ni promesa de
> estabilidad: la API cambia entre versiones. Cada cambio y cómo migrar están en el [CHANGELOG](CHANGELOG.md).

Palamedes fue un héroe griego de la guerra de Troya, célebre por su ingenio más que por su fuerza. La tradición le atribuye la invención de los dados y de los juegos de fichas, y según algunas versiones también la de varias letras del alfabeto. Cuentan que dedicó sus dados en el templo de Tique, la diosa de la fortuna, en Argos.

Este motor hace lo mismo: no es un juego, es de donde salen los juegos. Su símbolo es un dado: una cara es un cuadrado, el dado entero es un cubo, y el motor recorre ese mismo camino, del 2D al 3D.

*Primero el dado, después el juego.*

## Probarlo

Hace falta Rust estable, el target `wasm32-unknown-unknown` y `trunk`.

```bash
cargo run -p examples --bin clear_color                       # ventana en PC
cargo run -p examples --bin clear_color -- --capture out.png  # captura sin ventana
cargo run -p examples --bin sprite                            # sprite ampliado
cargo run --release -p examples --bin many_sprites            # 10.000 sprites
cargo run -p examples --bin character                         # personaje con WASD
cargo run -p examples --features dev --bin character          # lo mismo, con herramientas
cd examples && trunk serve                                    # navegador
cd examples && trunk serve sprite.html                        # sprite en el navegador
cargo run -p examples --bin text                              # textos
tools/check_web.sh                                            # el navegador se ve igual que PC
```

En Linux, compilar necesita `libasound2-dev` o el paquete equivalente, por el sonido.

En Linux, la captura necesita un driver de Vulkan. `mesa-vulkan-drivers` funciona aunque no haya placa
de video.

### Crear un juego
```bash
cargo install --git https://github.com/MNONM-Software/Palamedes.git --tag v0.13.0 palamedes-cli
palamedes new mi-juego
cd mi-juego && cargo run --features dev
```

Crea alguien que camina y junta monedas, para reemplazar por el juego. Con `--engine ../Palamedes` usa la copia
local del motor.

Para llegar con la idea armada está el skill `agent/skills/new-game`, que hace una entrevista y escribe los documentos
del juego. Es opcional.

### Publicar un juego
```bash
palamedes publish            # desde la carpeta del juego. Con `web`, `windows` o `linux`, sólo eso
```

Deja en `publish/` todo lo necesario para pasárselo a alguien, sin las herramientas de desarrollo:

| Archivo | Para qué |
|---|---|
| `mi-juego.html` | Se abre con doble clic, en cualquier sistema |
| `mi-juego-web.zip` | Subirlo a un sitio, como itch.io |
| `mi-juego-windows.zip` | Descomprimir y abrir el `.exe` |
| `mi-juego-linux.tar.gz` | Descomprimir y ejecutar. Desde Ubuntu 22.04 o equivalente (glibc 2.35) |

Hace falta `trunk` para la web, y Docker para Windows y Linux. Si falta algo, dice cómo instalarlo. La primera vez
baja el contenedor y tarda unos minutos más. Windows avisa que no conoce al editor, porque el programa no está firmado.

### Guardar valores, dejar marcas y conectar a Claude Code
```bash
cargo run -p palamedes-cli -- dev      # en una terminal, y dejarlo abierto
cargo run -p examples --features dev --bin character
```

Con Claude Code abierto en esta carpeta no hace falta el primer comando: `.mcp.json` lo abre solo. En un
juego se instala con `cargo install --git`, fijado al mismo tag que el motor.

La tecla a la izquierda del 1 abre las herramientas.

## Documentos
- [GENESIS.md](GENESIS.md): decisiones, arquitectura e hitos.
- [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md): cómo se comporta el motor por dentro.
- [DECISIONES.md](DECISIONES.md) y [CHANGELOG.md](CHANGELOG.md).

## Licencia
A elección de quien lo usa: [MIT](LICENSE-MIT) o [Apache 2.0](LICENSE-APACHE).

Dos cosas quedan afuera:
- **El logo** (`docs/img/`) es la identidad del proyecto, y sus derechos quedan reservados.
- **La tipografía Jersey 10**, que viene en el motor, es de The Soft Type Project Authors y lleva la
  [SIL Open Font License 1.1](crates/palamedes-render/assets/Jersey-OFL.txt).

Salvo que se aclare lo contrario, toda contribución enviada para incluirse en Palamedes queda bajo esas dos
licencias, sin condiciones adicionales.
