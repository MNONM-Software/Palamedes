# Cómo se usa Palamedes

Lo necesario para hacer un juego. Los ejemplos se compilan con cada versión del motor. Para más detalle, los comentarios
del código de `palamedes-core`, `palamedes-platform` y `palamedes-render`, que cargo baja a `~/.cargo/git/checkouts/`.

## Las piezas
- **`sim` tiene las reglas.** Un tipo con todo el estado, que implementa `Simulation` y avanza con `step`, 60 veces por
  segundo. La misma semilla y las mismas acciones dan siempre el mismo resultado.
- **`app` tiene el resto.** Un tipo que implementa `Game`:
  - `controls` convierte teclas y mouse en acciones, una vez por tick.
  - `draw` convierte el estado en un `Frame`, una vez por frame. No cambia nada.
  - `ticked` corre después de cada tick: ahí se disparan los sonidos.
- **Las perillas (`Tuning`)** son los números de `assets/data/tuning.json`. En modo desarrollo se mueven con el juego
  abierto.

## Medidas
X va a la derecha e Y hacia arriba. El centro del mundo es `(0, 0)`. Una unidad del mundo es un píxel del arte. Los ángulos
van en radianes y crecen hacia la izquierda; con 0 se mira a la derecha.

## Un tick, en orden
Decidir, mover, detectar sin cambiar nada, aplicar, limpiar. Lo que nace o muere se marca durante el tick, y entra o sale
de la lista recién en `clean`, una vez al final.

```rust
use palamedes_core::{Entities, Id, Interpolated, Vec2};

struct Ghost {
    position: Interpolated<Vec2>,
    life: f32,
}

fn hurt(ghosts: &mut Entities<Ghost>, hits: Vec<Id<Ghost>>) -> u32 {
    let mut defeated = 0;
    for id in hits {
        let Some(ghost) = ghosts.get_mut(id) else { continue };
        ghost.life -= 10.0;
        // `kill` es verdadero sólo la primera vez: dos golpes en un tick no son dos muertes.
        if ghost.life <= 0.0 && ghosts.kill(id) {
            defeated += 1;
        }
    }
    ghosts.spawn(Ghost { position: Interpolated::new(Vec2::ZERO), life: 30.0 });
    ghosts.clean();
    defeated
}
```

- **Referencias:** se guarda un `Id`, nunca un índice ni una referencia. Si la entidad murió, `get` da `None`.
- **Tiempos:** se cuentan en ticks (`TICKS_PER_SECOND` es 60), nunca con el reloj del sistema, que además falla en web.
- **Azar:** sólo con `Random`, guardado en el estado. Tiene `between`, `below`, `chance`, `unit` y `bits`.

## Movimiento
`Interpolated` guarda la posición del tick anterior y la actual, para que se vea fluido en cualquier monitor.

```rust
use palamedes_core::{Interpolated, TICKS_PER_SECOND, Vec2};

fn walk(position: &mut Interpolated<Vec2>, direction: Vec2, speed: f32) {
    position.start_tick(); // al empezar cada tick, también si no se mueve
    // Normalizada: si no, en diagonal iría más rápido.
    let step = direction.normalize_or_zero() * speed / TICKS_PER_SECOND as f32;
    position.move_to(position.current() + step);
}
```

Las reglas usan `current()` y el dibujo usa `at(alpha)`. Para un salto que no se tiene que ver en el medio,
`teleport_to`.

## Imágenes
Todas se cargan antes de abrir la ventana, desde bytes: en web no hay archivos.

```rust
use palamedes_render::{Image, RenderError, TextureId, Textures};

fn load(textures: &mut Textures, png: &[u8]) -> Result<TextureId, RenderError> {
    Ok(textures.add(Image::from_png(png)?)) // png: include_bytes!("../../assets/sprites/ghost.png")
}
```

Se dibujan al tamaño que tienen, salvo que se pida otro. Entran todas en una textura de 2048×2048, y si no alcanza el
motor usa hasta ocho capas. Cada capa ocupa 16 MB en la placa, y otro tanto si hay relieve.
Antes de tener arte alcanza con formas hechas por código.

Con un solo píxel blanco sale cualquier rectángulo: paneles, barras y botones.

```rust
use palamedes_render::{Color, Image, Size, Sprite, TextureId, Textures, Vec2};

fn load_pixel(textures: &mut Textures) -> TextureId {
    textures.add(Image { size: Size { width: 1, height: 1 }, pixels: vec![255; 4] })
}

/// Una barra que se vacía hacia la izquierda.
fn life_bar(pixel: TextureId, center: Vec2, part: f32) -> [Sprite; 2] {
    let size = Vec2::new(60.0, 6.0);
    let full = Vec2::new(size.x * part, size.y);
    let left = center - Vec2::new((size.x - full.x) / 2.0, 0.0);
    [
        Sprite::new(pixel, center).sized(size).colored(Color::rgb(20, 20, 20).with_alpha(160)),
        Sprite::new(pixel, left).sized(full).colored(Color::rgb(200, 60, 50)),
    ]
}
```

`colored` multiplica los colores de la imagen: el blanco toma cualquier color, y `Color::WHITE` no cambia nada.

## Textos
Una `Font` es una tipografía con un tamaño y un color. Se carga con las imágenes, y cada texto son sprites.

```rust
use palamedes_render::{Color, Font, RenderError, Sprite, Textures, Vec2};

fn load_fonts(textures: &mut Textures, ttf: &[u8]) -> Result<[Font; 2], RenderError> {
    let white = Color::rgb(255, 255, 255);
    Ok([
        // La que trae el motor, pixelada: por 1, por 2, por 3...
        Font::included(textures, 1, white)?,
        // Cualquier TTF u OTF, con bordes suaves. ttf: include_bytes!("../../assets/fonts/title.ttf")
        Font::smooth(textures, ttf, 32.0, white)?,
    ])
}

fn sign(font: &Font, text: &str, center: Vec2) -> Vec<Sprite> {
    let mut sprites = Vec::new();
    // `wrap` corta entre palabras. Para una sola línea alcanza con `line` o `centered`.
    for (row, line) in font.wrap(text, 200.0).iter().enumerate() {
        let down = row as f32 * font.line_height();
        sprites.extend(font.centered(line, center - Vec2::new(0.0, down)));
    }
    sprites
}
```

- **Tipografías pixeladas propias:** `Font::pixel`, con el tamaño para el que se dibujó. En otro tamaño se deforman.
- **Grosor:** `Font::weighted`, con una tipografía variable. 400 es normal y 700, negrita.
- **Otros colores:** cargarla en blanco y pintar cada letra con `Sprite::colored`. No ocupa más lugar.
- **Símbolos:** los de Europa occidental, con tildes y Ñ. Uno que falte se ve como un recuadro.
- **Lugar:** cada letra es una imagen más de la textura. Cargar sólo los tamaños que se usan.
- **Nitidez:** el texto crece con el arte. Con un `min_visible_height` chico, los bordes suaves se ven pixelados.
- Con luces, los textos van en `Frame::unlit`. Anotar cada tipografía en `CREDITOS.md`.

## Dibujar
```rust
use palamedes_render::{Camera, Color, Frame, Light, Lighting, Sprite, TextureId, Vec2};

fn draw(ghost: TextureId, letter: TextureId, player: Vec2, facing: Vec2) -> Frame {
    // Se ven por lo menos 360 unidades de alto, y el arte crece de a números enteros.
    let camera = Camera { center: player, min_visible_height: 360 };
    // En orden: el último queda arriba. `tagged` permite señalarlo en modo desarrollo.
    let sprites = vec![Sprite::new(ghost, player).rotated(facing.to_angle()).tagged("ghost", 0)];
    let lamp = Light {
        position: player,
        height: 20.0,
        radius: 120.0,
        color: Color::rgb(255, 180, 90),
        intensity: 1.2,
    };
    Frame {
        // Opcional. Sin `lighting`, todo se ve con sus colores.
        // `bloom` desparrama lo muy iluminado y `vignette` oscurece las esquinas. Con 0, nada.
        lighting: Some(Lighting {
            bloom: 0.5,
            vignette: 0.4,
            ..Lighting::new(Color::rgb(30, 34, 60), vec![lamp])
        }),
        // Encima de todo y sin oscurecerse: textos, carteles, fuego.
        unlit: vec![Sprite::new(letter, player + Vec2::new(0.0, 30.0))],
        ..Frame::new(Color::rgb(10, 10, 20), camera, sprites)
    }
}
```

`Camera::visible_size` dice cuánto se ve, para ubicar la interfaz en los bordes. `Textures::add_with_relief` suma un mapa de
relieve, para que cada figura se ilumine del lado de la luz.

## 3D
Una unidad es un metro. X va a la derecha, Y hacia arriba y Z hacia quien mira: el piso es XZ. Los modelos son `.glb` con
normales, UV e imágenes PNG cuadradas de 512 píxeles. Conviene un solo archivo con todos, porque comparten las imágenes.
Un material puede traer además relieve (`normalTexture`) y una imagen de lo que brilla (`emissiveTexture`), con las mismas UV. El
color de los vértices (`COLOR_0`) tiñe la imagen: sirve para manchas y rincones. Todo sale de Blender, sin código.

```rust
use palamedes_render::{
    Camera3d, Color, Corners, Group, Hit, Instance, Look, Model, ModelId, Quality, RenderError, Scene, Size, Sun,
    Textures, Vec2, Vec3,
};

fn load_house(textures: &mut Textures, glb: &[u8]) -> Result<ModelId, RenderError> {
    let mut models = Model::from_glb(glb)?; // por nombre. glb: include_bytes!("../../assets/town.glb")
    let mut take = |name: &str| models.remove(name).ok_or_else(|| RenderError::Model(format!("falta `{name}`")));
    // Desde 170 metros se dibuja la versión simple.
    Ok(textures.add_model(take("house")?.with_far(take("house_far")?, 170.0)))
}

// Una sola vez, y de nuevo sólo si algo cambia. Un grupo por cada pedazo del mapa, de unos cientos de metros.
fn block(house: ModelId) -> Group {
    let paint = Color::rgb(230, 200, 140); // para los materiales que empiezan con `tint`
    Group::new(vec![Instance::new(house, Vec3::new(10.0, 0.0, -5.0)).turned(1.57).tinted(paint).tagged("house", 7)])
}

// En cada frame, para `Frame { scene: Some(scene), ..Frame::new(..) }`. Los sprites quedan encima.
fn scene(blocks: &[Group], cars: Vec<Instance>) -> Scene {
    Scene {
        camera: Camera3d::around(Vec3::ZERO, 90.0, 0.5, 0.8), // qué mira, distancia, giro y altura
        sun: Sun {
            direction: Vec3::new(-0.6, 0.7, 0.4), // hacia el sol
            color: Color::rgb(255, 232, 200),
            intensity: 1.3,
            ambient: Color::rgb(166, 178, 196), // lo que llega del cielo
            ground: Color::rgb(120, 112, 96), // lo que devuelve el piso
        },
        groups: blocks.to_vec(), // gratis: son los mismos grupos
        moving: cars,
        lamps: vec![], // luces chicas cerca del piso, como las de una calle
        puffs: vec![], // humo, fuego o polvo
        view_distance: 1500.0,
        look: Look { corners: Some(Corners { strength: 1.0, reach: 3.0 }), ..Look::default() },
        quality: Quality::default(), // la mejor. Conviene que la elija quien juega
    }
}

fn under_the_mouse(scene: &Scene, mouse: Vec2, window: Size) -> (Option<Hit>, Option<Vec3>) {
    let ray = scene.camera.ray(mouse, window);
    (scene.pick(ray), ray.at_height(0.0)) // la copia con nombre, y el lugar del piso
}
```

`Look` también tiene `clouds` (sombras de nubes), `haze` (bruma baja), `glow` (resplandor), `exposure`, `contrast`, `saturation`
y `vignette`. Un material con emisión brilla, y `Instance::lit` lo prende o apaga: con eso se encienden las ventanas de noche. En
un `Lamp`, `walls` son los metros hasta la pared de cada lado (-X, -Z, +X, +Z), y `turn` las gira. Para un día que pasa, el juego cambia el `Sun`, el
color de fondo y el `Look` en cada frame. Cada parte cuesta trabajo de la placa: medir, y dejar que se pueda apagar.

**Para computadoras modestas,** `Quality` tiene `shadows` (2048, 1024 o 0 para apagarlas), `smooth` (los bordes suaves), `scale` (la
parte de los píxeles que tiene la escena) y `detail` (acerca los modelos simples). Junto con apagar `corners` y `glow` alcanza
para un menú de gráficos. Lo que más ahorra suele ser `scale`; `smooth` cuesta poco y se nota mucho. Se puede cambiar mientras se
juega, y se guarda con `Storage`.

Lo que no sale de copiar un modelo, como una calle con curvas o un muro, lo arma el juego con caras planas:

```rust
use palamedes_render::{Color, Group, Instance, Material, MaterialId, RenderError, Shape, Textures, Vec2, Vec3};

fn load_asphalt(textures: &mut Textures, glb: &[u8]) -> Result<MaterialId, RenderError> {
    let mut materials = Material::from_glb(glb)?; // por nombre. Sin imagen: Material::plain(color)
    let asphalt = materials.remove("asphalt").ok_or_else(|| RenderError::Model("falta `asphalt`".into()))?;
    Ok(textures.add_material(asphalt))
}

// Un tramo entre dos cortes de la calle. Cada corte tiene su lado izquierdo y su lado derecho.
fn street(asphalt: MaterialId, cuts: &[[Vec3; 2]], cars: Vec<Instance>) -> Group {
    let mut shape = Shape::new();
    for pair in cuts.windows(2) {
        // Vistas desde el frente, las esquinas van contra las agujas del reloj, y sin esquinas hacia adentro.
        let corners = [pair[0][0], pair[0][1], pair[1][1], pair[1][0]];
        // El lugar en la imagen: acá se repite cada cuatro metros.
        let corners = corners.map(|corner| (corner, Vec2::new(corner.x, corner.z) / 4.0));
        shape.polygon(asphalt, Color::WHITE, &corners);
    }
    Group::with_shape(cars, shape)
}
```

`shaded` es igual, con un color en cada esquina. `paint` pinta encima de lo sólido, a la misma altura, y deja ver lo de abajo:

```rust
use palamedes_render::{Color, MaterialId, Shape, Vec2, Vec3};

// Tierra que se pierde en el pasto: entera en el camino, y nada en el borde de afuera.
fn dust(shape: &mut Shape, dirt: MaterialId, road: [Vec3; 2], outside: [Vec3; 2]) {
    let at = |corner: Vec3, opacity: u8| (corner, Vec2::new(corner.x, corner.z) / 4.0, Color { a: opacity, ..Color::WHITE });
    shape.paint(dirt, &[at(road[0], 255), at(road[1], 255), at(outside[1], 0), at(outside[0], 0)]);
}
```

Lo pintado se ve en el orden en que se suma, y los grupos, en el orden de la escena. Toma luz y sombras, pero no da sombra, y no
tapa nada: sirve para el piso y las paredes, no para un vidrio. Pintar mucha pantalla cuesta: lo que de lejos no se nota, se saca.

Un terreno con relieve usa `ground`: mezcla hasta cuatro materiales según la parte que dice cada esquina. `water` es un lago: cada
esquina dice su profundidad, y donde es 0 o menos no hay agua. El fondo va abajo, con `ground`:

```rust
use palamedes_render::{Color, GroundCorner, MaterialId, Shape, Soil, Vec3};

// Una cuadrícula de `side` × `side` esquinas, del noroeste al sudeste. `heights` y `normals` tienen una por esquina.
fn land(grass: MaterialId, sand: MaterialId, side: u32, heights: &[Vec3], normals: &[Vec3]) -> Shape {
    let soils = [Soil { material: grass, size: 6.0 }, Soil { material: sand, size: 8.0 }]; // metros que cubre la imagen
    let corners: Vec<_> = heights.iter().zip(normals).map(|(&position, &normal)| {
        let beach = (1.0 - position.y).clamp(0.0, 1.0);
        GroundCorner { position, normal, parts: [1.0 - beach, beach, 0.0, 0.0], tint: Color::WHITE }
    }).collect();
    let squares = (0..side - 1).flat_map(|z| (0..side - 1).map(move |x| z * side + x));
    // Contra las agujas del reloj, vistos desde arriba.
    let triangles = squares.flat_map(|at| [[at, at + side, at + side + 1], [at, at + side + 1, at + 1]]);
    let mut shape = Shape::new();
    shape.ground(&soils, &corners, triangles.clone());
    // El agua está a la altura 0.
    let lake: Vec<_> = heights.iter().map(|at| (Vec3::new(at.x, 0.0, at.z), -at.y)).collect();
    shape.water(&lake, triangles);
    shape
}
```

El agua se ve como dice `Look::water`, y las olas se mueven con `water.time`, que cambia el juego. Refleja el cielo y el sol, no lo
que tiene alrededor. Conviene mandar sólo los triángulos que tienen agua.

**Humo, fuego, polvo y vapor** son bolas suaves (`Puff`) que dejan ver lo de atrás. El juego las mueve en cada frame, las agranda y
les saca transparencia hasta que no se ven:

```rust
use palamedes_render::{Color, Puff, Vec3};

// Para `Scene::puffs`. `seconds` avanza con el juego: en pausa se queda quieto.
fn smoke(chimney: Vec3, seconds: f32) -> impl Iterator<Item = Puff> {
    (0..20_u8).map(move |index| {
        let age = (seconds * 0.12 + f32::from(index) / 20.0).fract(); // de 0, cuando nace, a 1
        Puff {
            position: chimney + Vec3::new(age * 6.0, age * 14.0, 0.0),
            size: 1.0 + age * 5.0, // de lado a lado, en metros
            color: Color::rgb(110, 106, 102).with_alpha(((1.0 - age) * 200.0) as u8),
            lit: 0.0, // con 1 es fuego: muestra su color de noche y resplandece
            shape: f32::from(index) * 9.0 + seconds * 0.5, // cada una es distinta, y se revuelve
        }
    })
}
```

El orden lo pone el motor. No dan sombra ni se pueden señalar. Un fuego ilumina alrededor si además tiene un `Lamp`. Cada una pinta otra
vez los píxeles que cubre: unas decenas por columna alcanzan, y muchas grandes cerca del ojo son lo más caro de una escena.

Un `Shape` sigue las reglas de los grupos: se arma una vez, y de nuevo sólo si cambia. `Scene::pick` no lo ve: para eso está el
lugar del piso.

**Aspas, ruedas y ventiladores** son un modelo aparte, con el eje en su origen y mirando hacia +Z. `Instance::new(aspas, eje).turned(hacia)
.spun(segundos * 1.5)` los hace girar: `spun` es alrededor de su frente, y `turned` dice para dónde mira. Van en `Scene::moving`.

`Camera3d::to_screen` ubica un cartel sobre algo. `Mouse::scrolled` es la ruedita. Los modelos no tienen transparencias (un vidrio) ni animaciones, y con
escena no se usa `lighting`.

## Teclado y mouse
```rust
use palamedes_core::Vec2;
use palamedes_platform::{Key, Keyboard, Mouse, MouseButton};
use palamedes_render::{Camera, Size};

fn read(keyboard: &Keyboard, mouse: &Mouse, seen: Option<(Camera, Size)>) -> (bool, bool, Option<Vec2>) {
    let runs = keyboard.is_down(Key::ShiftLeft); // mientras se mantiene
    // Una vez por toque o por clic.
    let delivers = keyboard.was_pressed(Key::Space) || mouse.was_pressed(MouseButton::Left);
    // El lugar del mundo bajo el mouse, con la cámara y el tamaño del último `draw`.
    let target = seen.zip(mouse.position()).map(|((camera, size), point)| camera.to_world(point, size));
    (runs, delivers, target)
}
```

## Sonidos
El estado guarda la lista de lo que pasó en el tick, que se vacía al empezar cada `step`. `ticked` la traduce.

```rust
use palamedes_platform::{Audio, Sound};

enum Event {
    Step,
    Caught,
}

fn play(events: &[Event], step: &Sound, caught: &Sound, audio: &mut Audio) {
    for event in events {
        match event {
            Event::Step => audio.play(step, 0.4), // de 0 a 1
            Event::Caught => audio.play(caught, 0.8),
        }
    }
}
```

`Sound::from_wav` lee un WAV sin comprimir. El mismo sonido se oye una vez por frame y hasta cuatro a la vez. En web, el
sonido arranca con la primera tecla.

### Música
Un tema son de una a ocho capas en OGG Vorbis que suenan juntas, por ejemplo una por instrumento. Todas duran lo mismo y tienen la
misma frecuencia. Al terminar vuelve a empezar, sin corte.

```rust
use palamedes_platform::{Audio, Music};

fn music(calm: &Music, fight: &Music, is_fighting: bool, people: usize, audio: &mut Audio) {
    if is_fighting {
        audio.play_music(fight, &[1.0], 0.5);
    } else {
        // La guitarra siempre, y la flauta sólo cuando hay gente.
        let flute = if people > 2 { 1.0 } else { 0.0 };
        audio.play_music(calm, &[1.0, flute], 2.0);
    }
}
```

- Se llama en cada `ticked` con lo que tiene que sonar **ahora**. Si ese tema ya suena, sigue, y sólo cambian los volúmenes. Si es
  otro, entra desde el principio mientras el anterior se va.
- El último número son los segundos que tarda en ir del silencio a todo el volumen.
- `audio.stop_music(1.0)` la apaga. `Music::from_ogg(&[include_bytes!("guitar.ogg"), include_bytes!("flute.ogg")])` la lee, y
  `music.seconds()` dice cuánto dura una vuelta.
- Con MP3 el bucle se corta, porque el formato agrega silencio: exportar directo a OGG.

## Pantallas y pausa
Inicio, partida, pausa y final son un `enum` en el estado. `step` mira en cuál está y avanza sólo lo que corresponde.

## Guardar la partida
`Storage` guarda textos con un nombre. El estado ya se puede escribir como JSON, porque `Simulation` lo pide.

```rust
use palamedes_platform::{PlatformError, Storage};

fn best_score(score: u32) -> Result<u32, PlatformError> {
    let storage = Storage::new("ghosts")?; // el nombre del juego
    let before = storage.load("best")?.and_then(|text| text.parse().ok()).unwrap_or(0);
    if score > before {
        storage.save("best", &score.to_string())?;
    }
    Ok(score.max(before))
}
```

- **Cuándo:** cada tanto desde `ticked`, y en `closed`. En web `closed` puede no llegar.
- **Versiones:** guardar un número de versión al lado del estado. Si una partida vieja no se puede abrir, avisar y conservarla.
- **Límite:** el navegador da unos 5 millones de letras por sitio, y el motor comprime: entran unos 80 MB de JSON. Si no entra, `save` da un error: mostrarlo.

## Comprobar sin jugar
- **Tests en `sim`:** partidas enteras en milisegundos. Conviene probar cada regla, y que una partida grabada se repita
  igual.
- **`--capture 600 out.png`:** una imagen del tick 600, sin ventana. Mirarla después de cada cambio visual.
- **Modo desarrollo (`--features dev`):** pausa, avance de a un tick, perillas y marcas. La tecla a la izquierda del 1 abre
  las herramientas.

## Lo que no hay
Botones y paneles, mapas de baldosas, choques, búsqueda de caminos, joystick ni multijugador. Lo que haga falta se resuelve en el juego, y se anota para proponerlo en el motor.
