# Génesis: Palamedes, un motor en Rust para prototipar juegos con IA

**Palamedes** es el motor (repo `palamedes`). `arena` es el nombre provisorio del primer juego y de su repo. Este archivo vive en el repo del motor.

## 1. Qué es y para qué

**Premisa fundamental:** Palamedes está diseñado desde el inicio para que un agente (LLM) desarrolle juegos con él, con un humano que diseña y juzga. Toda decisión se mide contra eso.

**Para qué sirve:** pasar de una idea a algo jugable lo más rápido posible. Empieza en 2D y eventualmente tiene que soportar 3D.

- El agente **desarrolla** los juegos, y para eso también los **juega y prueba**.
- El humano **define** (reglas, mecánicas, escenas, personajes, alcance) y **juzga** (si es divertido, si se entiende, si está terminado).
- No hay un LLM dentro de los juegos publicados.

**La medida de éxito:** cuánto pasa entre describir una idea y jugarla, y cuántas veces tuvo que intervenir MNONM. Se anota en cada juego. Si no mejora entre versiones del motor, la premisa no se está cumpliendo.

Objetivos de MNONM, en orden:
1. Definir la arquitectura del motor y entender cómo funciona por dentro.
2. Terminar juegos chicos y jugables.
3. Que el motor quede mejor después de cada juego.

El motor **crece por necesidades reales de los juegos, no por anticipación**.

### El nombre (texto para el README)

Palamedes fue un héroe griego de la guerra de Troya, célebre por su ingenio más que por su fuerza. La tradición le atribuye la invención de los dados y de los juegos de fichas, y según algunas versiones también la de varias letras del alfabeto. Cuentan que dedicó sus dados en el templo de Tique, la diosa de la fortuna, en Argos.

Este motor hace lo mismo: no es un juego, es de donde salen los juegos. Su símbolo es un dado: una cara es un cuadrado, el dado entero es un cubo, y el motor recorre ese mismo camino, del 2D al 3D.

*Primero el dado, después el juego.*

## 2. Decisiones tomadas

| Tema | Decisión |
|---|---|
| Lenguaje | Rust estable, edición 2024, **para el motor y para los juegos**. Sin scripting (ver abajo) |
| Idioma | **Código siempre en inglés**: identificadores, comentarios, mensajes de error, commits y nombres de crates, carpetas y archivos que usa el código. La documentación puede ir en castellano (`DECISIONES.md`, `DISENO.md`, `MEMORIA.md`, `CREDITOS.md`, `CHANGELOG.md`) |
| Plataformas | PC (Windows y Linux) y web (WASM), las dos desde el hito 1 |
| Ventana e input | `winit`, última versión estable (no beta) |
| Gráficos | `wgpu`, shaders en WGSL. La versión la marca `egui` (ver abajo) |
| Límites gráficos | Los de WebGL2, también en 3D |
| Matemática | `glam` (vectores y matrices 2D y 3D) |
| Audio | `kira` |
| Tiempo | `web-time` en lugar de `std::time` |
| Build web | `trunk` |
| Repos | Uno para el motor, uno de prototipos y uno por juego que se gana seguir |
| Uso del motor | Librería: dependencia git fijada a un tag |
| Paneles de desarrollo | `egui` |
| Conexión con el agente | MCP propio del motor, más comandos de terminal |
| Agente | Claude Code común. No se depende de ninguna otra herramienta |
| Datos | JSON con `serde`, con recarga en vivo |
| Arte de `arena` | Pixel art 32×32, vista desde arriba |

No se usan Bevy ni otro motor o framework de ECS: la arquitectura es parte de la diversión.

**Por qué los juegos no usan scripting:** en una medición del 29/12/2026, con unas 5.000 líneas de lógica y 2 núcleos, recompilar un cambio de mecánica en PC tardó entre 1,3 y 2 segundos. A cambio, el compilador revisa todo lo que escribe el agente y hay un solo lenguaje. Falta medir la web. **Se reabre** si en el hito 4 el ciclo completo supera los 5 segundos en PC o los 10 en web. En ese caso, evaluar Luau primero: en la misma prueba movió 1.000 enemigos en 0,14 ms por tick, contra 2,4 ms de Rhai.

**Versión de `wgpu`:** al 29/12/2026, `egui` 0.38.1 usa `wgpu` 30.0.2 y `winit` 0.30.13, aunque existe `wgpu` 31. Usar la versión de `wgpu` que pida `egui`, para no tener dos en el mismo programa.

**Fuera de alcance por ahora:** editor tipo Unity (jerarquía, inspector completo), chat propio, multijugador, consolas, móviles, sistema de plugins, hilos en web, exportadores a otros motores, dar soporte a terceros que usen el motor. Un juego futuro puede reabrir cualquiera de estos puntos, con una entrada en `DECISIONES.md`.

## 3. Quién hace qué

### En el motor

**MNONM define la arquitectura y cómo se comporta el motor por dentro. Claude escribe todo el código**, también `palamedes-core` y el render.

Para cada parte del motor:
1. Antes de escribir, Claude explica cómo funcionaría por dentro, con opciones, costos y una recomendación.
2. Se discute con el detalle técnico que MNONM quiera, y decide MNONM.
3. Claude anota la decisión, la implementa y muestra cómo quedó.

### En los juegos

El agente escribe todo el código, desde `arena`. Lo del humano:

| Qué | Cómo lo expresa |
|---|---|
| Fantasía del juego, reglas, mecánicas, condiciones, alcance, público | `DISENO.md` y el chat |
| Personajes, historia, progresión, dirección de arte y sonido | `DISENO.md`, referencias |
| Escenas y niveles | Palabras, boceto o edición exacta |
| Números y game feel | Perillas, con el juego corriendo |
| Juicio | Jugar y marcar; elegir entre variantes |

- Si algo del diseño no está definido, el agente decide según la fantasía del juego, lo dice y lo anota. Pregunta solo si cambia el rumbo.
- Ante una mecánica con más de una interpretación razonable, ofrece dos o tres **variantes jugables** en lugar de discutirlas en abstracto.
- El agente nunca afirma que algo es divertido.

## 4. Arquitectura

Repos clonados como carpetas hermanas:

```text
palamedes/                  # el motor (librería)
├── Cargo.toml              # workspace
├── GENESIS.md
├── CLAUDE.md
├── DECISIONES.md
├── CHANGELOG.md
├── crates/
│   ├── palamedes-core/     # sin GPU ni ventana: IDs, azar, timestep, repeticiones
│   ├── palamedes-render/   # wgpu; módulos gpu, camera y sprites
│   ├── palamedes-platform/ # winit, input, audio, assets
│   ├── palamedes-dev/      # modo desarrollo: paneles, comandos, conexión
│   └── palamedes-cli/      # programa `palamedes`: crear juegos, servidor MCP
├── agent/                  # guía y skills para el agente, con la versión
├── templates/              # juego mínimo que ya corre
└── examples/               # demos mínimas, en PC y web

arena/                      # el primer juego
├── Cargo.toml              # workspace; fija la versión del motor
├── CLAUDE.md
├── DISENO.md               # reglas y decisiones de diseño
├── MEMORIA.md              # preferencias que solo valen para este juego
├── DECISIONES.md
├── sim/                    # crate arena-sim: lógica pura
├── app/                    # crate arena: main, une sim con el motor
├── assets/                 # sprites, audio, data (JSON)
├── replays/                # partidas grabadas que sirven de test
├── marks/                  # notas de MNONM mientras juega; se borran al resolverlas
└── web/                    # index.html para trunk

prototypes/                 # un solo repo; cada prototipo, una carpeta con su propia versión del motor
```

**Dependencias:**
- Los juegos dependen del motor. **El motor nunca conoce a un juego**: si aparece la palabra "enemy" o "weapon" en su repo, está mal ubicada.
- Del motor, `sim` solo usa `palamedes-core`.
- `palamedes-core` y `palamedes-render` no dependen de los otros crates del motor.
- `app` lee el estado de `sim` y arma la lista de sprites para `palamedes-render`.
- `palamedes-dev` no se incluye en el juego publicado: se activa con una feature de Cargo.
- Los juegos no dependen directamente de `wgpu`, `winit`, `kira` ni `egui`, ni ven sus tipos. Así, actualizar esas librerías es un problema del motor.

### Versiones del motor
- Cada juego fija un tag, el mismo para todos los crates del motor:

```toml
[workspace.dependencies]
palamedes-core     = { git = "URL_DE_PALAMEDES", tag = "v0.1.0" }
palamedes-render   = { git = "URL_DE_PALAMEDES", tag = "v0.1.0" }
palamedes-platform = { git = "URL_DE_PALAMEDES", tag = "v0.1.0" }
palamedes-dev      = { git = "URL_DE_PALAMEDES", tag = "v0.1.0" }
```

- **Un cambio en el motor no afecta a ningún juego** hasta que ese juego sube de versión. Subirla incluye arreglar el juego, en un commit propio.
- Ningún juego está obligado a actualizarse. Un juego terminado puede quedarse para siempre en su versión.
- Mientras sea `0.x`: cambio que rompe la API, sube el segundo número (`0.2.0`); arreglo o agregado compatible, el tercero (`0.1.1`).
- Los tags publicados no se mueven ni se borran: los juegos viejos dependen de ellos.
- Cada tag tiene su entrada en `CHANGELOG.md`; si rompe algo, explica cómo migrar.
- Si un juego viejo necesita un arreglo sin actualizarse, se crea una rama desde su tag y se publica un tag nuevo.

### Trabajar en el motor y un juego a la vez
Para probar cambios sin publicar un tag por cada uno, el juego apunta a la copia local desde `.cargo/config.toml`, que va en `.gitignore`:

```toml
[patch."URL_DE_PALAMEDES"]
palamedes-core     = { path = "../palamedes/crates/palamedes-core" }
palamedes-render   = { path = "../palamedes/crates/palamedes-render" }
palamedes-platform = { path = "../palamedes/crates/palamedes-platform" }
palamedes-dev      = { path = "../palamedes/crates/palamedes-dev" }
```

Al activarlo hay que correr `cargo update palamedes-core palamedes-render palamedes-platform palamedes-dev`. Sin eso, Cargo puede ignorar el patch y seguir usando la versión del tag. Se confirma con `cargo tree`: el motor tiene que aparecer con la ruta local.

**Antes de commitear el juego:**
1. Commit y tag en el motor, y push de los dos.
2. Desactivar el patch, renombrando `config.toml` a `config.toml.off` (también en `.gitignore`).
3. Restaurar `Cargo.lock` con `git restore Cargo.lock`, porque el patch lo modifica. Si en el medio se agregaron otras dependencias, Cargo las vuelve a sumar al compilar.
4. Actualizar el tag en `Cargo.toml` y volver a verificar.

### Cómo madura el motor
- **Nace en el motor** solo la base: ventana, input, loop, render de sprites, cámara, audio, carga de assets, azar, IDs, repeticiones y el modo desarrollo.
- **Todo lo demás nace en el juego.** Se muda al motor cuando un segundo juego lo necesita, con los dos casos a la vista.
- **El motor se prueba solo**, con tests y `examples/`, porque los juegos fijados a versiones viejas no detectan regresiones.
- **Cada juego suma dos o tres capacidades nuevas** al motor, elegidas antes de empezar.
- **Al cerrar un juego:** retrospectiva en `DECISIONES.md` del motor (qué molestó, qué se muda, qué se borra), una sesión de limpieza y una versión nueva.

### Reglas de `sim`
- Cada juego tiene la suya. No depende de `wgpu`, `winit`, `kira`, archivos ni reloj.
- Avanza solo con `step(input)`, a 60 ticks por segundo fijos.
- El azar sale de un generador propio con semilla, guardado en el estado.
- Mismo binario + misma semilla + mismos inputs = mismo resultado.
- `sin`, `cos` y similares van por el crate `libm`, para reducir diferencias entre PC y web. Eso incluye las rotaciones de `glam`: revisar su feature `libm`.
- Nada de recorrer un `HashMap` cuando el orden afecta el resultado.
- Las entidades viven en arrays y se referencian por ID con generación, nunca con `Rc<RefCell<…>>`.
- **Todo el estado se puede guardar y restaurar** con `serde`.
- Emite eventos (`EnemyKilled`, `ShotFired`) que `app` traduce a sonidos y efectos.

### Preparar el 3D sin construirlo
Hacer ahora, porque cuesta poco y después sería caro:
- **Separar la base de la GPU del dibujo 2D.** En `palamedes-render`, el módulo `gpu` (dispositivo, superficie, texturas, shaders) no sabe qué es un sprite. `sprites` se apoya en él, y las mallas 3D van a ser un módulo hermano.
- **La cámara entrega una matriz 4×4** de vista y proyección. En 2D es ortográfica; en 3D será en perspectiva, sin cambiar la interfaz.
- **El frame se arma por pasadas.** Hoy hay una; después se suman la de 3D, con depth buffer, y la interfaz 2D encima.
- **Una sola convención de ejes**, documentada en `palamedes-core`: X a la derecha, Y arriba, sistema de mano derecha.
- **`palamedes-core` y `palamedes-platform` no asumen 2D.** Nada de posiciones ni tamaños de sprite ahí.

No hacer hasta que un juego 3D lo pida: mallas, luces, materiales, depth buffer, carga de glTF, animación esquelética, física 3D ni grafo de escena. Tampoco usar `Vec3` "por las dudas": un juego 2D usa `Vec2`.

### Reglas de `palamedes-render`
- Sprites: instancing con vertex buffers y un atlas de texturas.
- Sin compute shaders ni storage buffers, porque WebGL2 no los tiene.
- Uniforms alineados a 16 bytes.
- Para pixel art: filtrado `nearest` y escalado entero. El filtrado se elige por textura, no es global.

### Reglas de `palamedes-platform` y `app`
- Timestep fijo con acumulador (en `palamedes-core`), interpolación al dibujar y tope de ticks por frame.
- Los assets se piden por una interfaz propia: disco en PC, HTTP en web. Nadie más abre archivos.

### Reglas de la API, pensando en el agente
Ningún modelo conoce Palamedes, así que el motor tiene que explicarse solo.
- **Una sola forma de hacer cada cosa.** API chica y nombres predecibles.
- **Los errores dicen cómo arreglarse:** "No sprite named `slime`; loaded sprites are `slime_green` and `slime_red`".
- **Todo es texto:** escenas, stats y animaciones. Sin formatos binarios propios.
- **La guía de `agent/` viaja con cada versión.** Es corta, y sus ejemplos se compilan como tests.
- **Arte y sonido provisorios incluidos:** formas, colores y efectos generados, para no frenar por un asset.

## 5. Modo desarrollo

El juego ocupa la pantalla y las herramientas aparecen encima cuando se piden. Funciona igual en PC y web. **No es un editor tipo Unity.**

**Regla para agregar herramientas:** una herramienta visual entra solo si es más rápida o más precisa que decírselo al agente. Mover un árbol a mano pasa; crear un enemigo desde un menú, no.

### Para el humano

| Herramienta | Qué hace | Cuándo |
|---|---|---|
| **Pausa y avance por tick** | Congela y avanza de a uno | Hito 5 |
| **Señalar** | Seleccionar un objeto o zona, para decir "este, más lento" | Hito 5 |
| **Perillas** | Cambian valores en vivo y los guardan en el JSON | Hito 5 |
| **Marcar** | Guarda en `marks/` una nota con tick, estado, captura y repetición | Hito 5 |
| **Variantes** | Cambiar entre versiones de una mecánica | Hito 6 |
| **Bocetar** | Pintar manchas y flechas que el agente convierte en escena | Segundo juego |
| **Mover objetos** | Edición exacta de la escena | Cuando un juego lo pida |

**Valores fijados:** MNONM puede fijar un valor desde las perillas. Se guarda en `assets/data/pinned.json` con su ruta y su valor. El agente no lo cambia sin permiso, y la verificación falla si el valor ya no coincide.

### Para el agente
Comandos del propio juego en modo desarrollo, sin ventana:
- **Correr** N ticks con una semilla y unos inputs, y devolver el estado en JSON
- **Capturar** un tick como PNG
- **Repetir** una partida grabada y avisar en qué tick difiere
- **Verificar** datos, referencias y valores fijados

Con el juego abierto, por MCP: leer el estado, la selección y las marcas; pausar, avanzar, cambiar valores y capturar.

**Conexión:** `palamedes` levanta un servidor local que habla MCP con el agente. El juego se conecta a él por WebSocket, tanto en PC como en web, porque una página no puede recibir conexiones. El servidor escribe los archivos. Escucha solo en `127.0.0.1` y existe solo en modo desarrollo.

### Recompilar sin perder el momento
Al cambiar código, el juego guarda su estado, recompila y vuelve al mismo tick. Si el estado cambió de forma y no se puede restaurar, repite los inputs desde el inicio. Si tampoco se puede, arranca de cero y lo avisa.

### Memoria del agente

| Capa | Dónde vive |
|---|---|
| Cómo trabaja MNONM, en todo | Su configuración global de Claude Code |
| Preferencias de un juego | `MEMORIA.md` del juego |
| Cómo se usa el motor | `agent/`, con cada versión de Palamedes |

- Si chocan, gana la del juego. Una preferencia pasa a ser global solo si MNONM lo confirma.
- La memoria guarda gustos; `DISENO.md` guarda decisiones.

## 6. De prototipo a juego

1. **Nace descartable**, en `prototypes/`, desde una plantilla. No se le pide código prolijo ni tests completos, pero sí `sim` separada y reproducible.
2. **Se juega y se decide.** La mayoría se descarta, con una línea en `prototypes/README.md` sobre qué se aprendió.
3. **El que es divertido se muda** a su propio repo y ahí se ordena.
4. **Cuando se decide terminarlo**, se elige el camino:

| Si el juego necesita | Camino |
|---|---|
| 2D o 3D simple, en PC y web | Publicar con Palamedes |
| Consolas, celulares, 3D exigente o un equipo grande | Migrar a un motor más potente |

**Para que migrar sea posible,** lo que define al juego vive en formatos neutros: Markdown, JSON, PNG y audio común. Nada importante queda solo en el código. Las repeticiones sirven de referencia: se corren los mismos inputs en la versión nueva y se comparan los resultados, sin esperar una copia idéntica.


## 7. Trampas de la web

- La inicialización de `wgpu` es asíncrona y en el navegador no se puede bloquear el hilo. No usar `pollster` en WASM.
- `std::time::Instant` falla en WASM.
- No hay sistema de archivos.
- El audio necesita una acción del usuario: arrancar con "Presioná para empezar".
- `kira` en WASM no hace streaming ni carga desde archivos: se le pasan los bytes ya descargados.
- Al cambiar de pestaña el loop se frena. Descartar el tiempo acumulado al volver.

## 8. Hitos

No se empieza un hito sin cerrar el anterior. Todos se verifican en **PC y navegador**. El código lo escribe siempre el agente.

| # | Hito | Está terminado cuando |
|---|---|---|
| 1 | Ventana con color de fondo | Abre en PC y navegador, soporta cambios de tamaño y el agente obtiene una captura sin ventana |
| 2 | Triángulo, después sprite con textura | Se ve un sprite 32×32 nítido |
| 3 | 10.000 sprites con instancing | Tiempo por frame medido y anotado en los dos |
| 4 | Loop fijo y personaje que se mueve | Se mueve igual a 60 y a 144 Hz; una repetición da el mismo resultado; el estado se vuelca y se restaura; ciclo de recompilación medido |
| 5 | Modo desarrollo | MNONM señala un objeto, mueve una perilla y deja una marca; el agente lee las tres cosas por MCP |
| 6 | `arena` jugable | Se juega una partida completa y MNONM eligió entre variantes de al menos una mecánica |
| 7 | Sonido y feedback visual | MNONM aprueba golpes, muertes y mejoras |
| 8 | Balance por simulación | Un comando corre 500 partidas sin ventana y compara armas |
| 9 | Primer prototipo desde plantilla | Un agente sin contexto previo, solo con la guía, hace un juego nuevo; se anota tiempo e intervenciones |

**Alcance del hito 6:** un mapa, un arma, dos enemigos, tres mejoras y partidas de cinco minutos. Colisiones con grilla espacial, que nace en `arena`. Nada más.

El hito 8 necesita un jugador automático simple. Compara armas entre sí; no dice si el juego es divertido.

**El hito 9 es la prueba de la premisa.** `arena` va a ser lento, porque se construye el motor al mismo tiempo; la velocidad se mide recién acá. **Cerrado el 30/12/2026** con Ludo Magic survivors: 53 minutos hasta algo jugable. El agente también leyó `arena`, así que falta probar si la guía alcanza sola (`docs/MEDICIONES.md`).

Al cerrar cada hito que cambie el motor se publica una versión. El hito 1 publica la `v0.1.0`. Al terminar `arena`: retrospectiva, limpieza y versión nueva.

### Juegos siguientes (propuesta, sin compromiso)

| Juego | Qué le suma al motor |
|---|---|
| Roguelike por turnos en grilla | Tilemaps, texto e interfaz, guardado, bocetar |
| Combate táctico chico | Pathfinding, animaciones encadenadas, menús |
| **City builder en 3D (el próximo)** | Mallas, glTF de modelos quietos, cámara en perspectiva, depth buffer, una luz, señalar en 3D, interfaz y guardado |
| `arena` en 3D: la misma `sim`, otra `app` | Animación esquelética, colisiones 3D |

El city builder es la puerta de entrada al 3D: casi todo está quieto y en grilla. El agente que lo haga usa sólo la guía, sin mirar los juegos anteriores. Si se hace `arena` en 3D, va en un repo propio, y `arena-sim` se usa como dependencia fijada a un tag, igual que el motor.

El 3D mantiene WebGL2, sin compute shaders. Las sombras y la física esperan a que un juego las pida.

## 9. Arte y audio

- **Hitos 1 a 6:** figuras geométricas o assets CC0 de Kenney. No se paga nada.
- **Hito 7:** efectos con jsfxr, exportados a archivo.
- **Cuando el juego ya sea divertido:** evaluar PixelLab (tiene MCP para Claude Code) para sprites y Stable Audio para música.

Para todo sprite de `arena`: 32×32, vista desde arriba, fondo transparente y la paleta única del proyecto (16 a 32 colores), que se define antes de generar el primero.

Registrar cada asset en `CREDITOS.md`, dentro de `assets/` de cada juego, con origen, licencia y si se hizo con IA. Steam pide declarar el contenido generado con IA que llega al jugador.

## 10. Reglas de trabajo

- **El juego manda:** nada entra al motor si un juego no lo necesita en esa misma sesión.
- **Sin abstracciones anticipadas:** un trait con una sola implementación necesita una razón.
- **Limpieza:** se pule el motor al cerrar un juego, no en medio de un hito, salvo que bloquee.
- **Dependencias:** consultar antes de agregar un crate que no esté en este archivo.
- **APIs:** `wgpu`, `winit`, `egui` y `glam` cambian seguido. Leer la documentación de la versión fijada en `Cargo.lock`, no escribir de memoria.
- **Versiones:** no actualizar `wgpu`, `winit`, `egui` ni `glam` en medio de un hito.
- **`unsafe`:** prohibido, salvo acuerdo explícito.
- **`unwrap()`:** permitido en tests y prototipos; en el resto, `expect` con motivo o error propagado.
- **Commits:** chicos, uno por idea. No commitear si falla la verificación.
- **Seguridad:**
  - Las API keys (PixelLab u otras) van en variables de entorno, nunca en el repo. Un secreto que llegó a Git se rota: borrarlo del historial no alcanza.
  - El CI busca secretos con `gitleaks` y revisa las dependencias con `cargo audit`, en cada PR.
  - Antes de sumar o actualizar una dependencia, buscar sus vulnerabilidades vigentes y anotarlas en `docs/SECURITY-BASELINE.md`. Si no se puede buscar, avisar.
- **Decisiones:** cada cambio de arquitectura se anota en el `DECISIONES.md` del repo que corresponda, con fecha, motivo y alternativa descartada.

### Verificación antes de dar algo por terminado

En cada repo que se tocó:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p arena --target wasm32-unknown-unknown      # en el juego
cargo check -p examples --target wasm32-unknown-unknown   # en el motor
```

Si el cambio es visual, además hay que verlo correr en PC y en el navegador. Claude revisa una captura antes de decir que algo se ve bien. Cómo se siente lo juzga MNONM.
