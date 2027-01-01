# Changelog

Este repo empieza en la `0.13.0`. Las versiones anteriores no tienen tag acá.

## 0.25.0 (01/01/2027)
- `palamedes-render`: una copia también gira sobre su frente, como una rueda o las aspas de un molino: `Instance::spun`. El eje pasa
  por el origen del modelo, y se suma al giro de siempre (`turned`). Las sombras, la luz y los clics lo siguen.

**Cómo migrar:** `Instance` tiene un campo más, `spin`. El que usa `Instance::new` no cambia nada, y el que nombra todos los campos
agrega `spin: 0.0`. Un juego 2D no cambia.

## 0.24.0 (01/01/2027)
- `palamedes-render`: humo, fuego, polvo y vapor. `Scene::puffs` son bolas suaves (`Puff`) que dejan ver lo de atrás: el juego las
  mueve, las agranda y las apaga. Toman la luz del sol y la bruma, no dan sombra, y con `lit` brillan solas. Sin ninguna, no cuestan
  nada.

**Cómo migrar:** una `Scene` necesita un campo más, `puffs: vec![]`. Un juego 2D no cambia.

## 0.23.0 (01/01/2027)
- `palamedes-render`: terrenos con relieve y lagos, en las piezas que arma el juego:
  - `Shape::ground` mezcla hasta cuatro materiales (`Soil`) según lo que dice cada esquina (`GroundCorner`): pasto, tierra, roca,
    arena. La luz cambia de a poco de una esquina a la otra.
  - `Shape::water` es la superficie de un lago: olas, reflejo del cielo y del sol, y una orilla que deja ver el fondo. Cómo se ve
    está en `Look::water`.
- Un farol sobre una loma ya no ilumina lo que está abajo.

**Cómo migrar:** `Look` tiene un campo más, `water`. Un juego que termina su `Look` con `..Look::default()` no cambia nada, y el que
nombra todos los campos agrega `water: Water::default()`. Un juego 2D no cambia.

## 0.22.0 (01/01/2027)
- `palamedes-platform`: música en bucle. `Music::from_ogg` lee de una a ocho capas en OGG Vorbis, que suenan juntas, y
  `Audio::play_music` dice qué tema suena y con qué volumen cada capa. Cambiar de tema o de volumen es gradual.
  `Audio::stop_music` la apaga.
- Se descomprime mientras suena: ocupa en memoria lo mismo que sus archivos, y no frena el juego al empezar un tema.

**Cómo migrar:** `PlatformError` tiene un caso más, `Music`. Un juego que no los nombra a todos no tiene que cambiar nada.

## 0.21.0 (01/01/2027)
- `palamedes-render`: las piezas que arma el juego se pueden pintar y teñir:
  - `Shape::paint` pinta encima de lo que ya está: líneas de una calle, manchas, tierra que se pierde en el pasto. Deja ver lo de
    abajo según la transparencia de la imagen y la del color de cada esquina, y toma la luz y las sombras.
  - `Shape::shaded` es una cara sólida con un color en cada esquina, para que un piso grande no se vea todo igual.

**Cómo migrar:** no hay que cambiar nada. `Shape::polygon` sigue igual, y un juego 2D no cambia.

## 0.20.0 (31/12/2026)
- `palamedes-render`: los modelos muestran más de lo que trae su `.glb`:
  - El relieve (`normalTexture`): un ladrillo o una teja cambian la luz, sin sumar triángulos.
  - La imagen de lo que brilla (`emissiveTexture`): una ventana prendida deja ver qué hay adentro.
  - El color de los vértices (`COLOR_0`), que oscurece o tiñe la imagen: manchas, humedad y rincones pintados en el modelo.
- Vale también para las piezas que hace el juego con `Material::from_glb`.

**Cómo migrar:** no hay que cambiar nada. Si un `.glb` ya traía alguna de las tres cosas, ahora se ve: si no gusta, se saca al
exportarlo. Las imágenes de un mismo material tienen que usar las mismas coordenadas, y si no, el error dice cuál es. Un juego 2D
no cambia.

## 0.19.0 (31/12/2026)
- `palamedes-render`: las imágenes que no entran en una textura de 2048×2048 van a otras capas, hasta ocho. Un juego que entra
  en una no cambia en nada.
- `examples`: `layers`. El CI lo compara en el navegador con la captura de PC.

**Cómo migrar:** `RenderError::AtlasFull` tiene un campo más, `layers`. Un juego que no lo nombra no tiene que cambiar nada.

## 0.18.0 (31/12/2026)
- `palamedes-render`: una escena grande se dibuja entre 1,6 y 2,3 veces más rápido, con la misma imagen. No hay que hacer nada:
  - Las sombras y los rincones usan una copia liviana de cada modelo, sólo con los lugares de sus esquinas.
  - No se dibuja lo que da sombra fuera de la pantalla, ni las copias que no se ven de un grupo que se ve a medias.
  - Las copias del mismo modelo que están en grupos distintos se dibujan juntas.
- `Scene::quality` dice cuánto trabajo se le da a la placa: `shadows`, `smooth`, `scale` y `detail`. Es para que cada jugador elija.
- La versión simple de un modelo se elige por copia, y no por grupo entero.
- `palamedes-platform`: en el navegador, `Storage` comprime lo que guarda. Un estado en JSON ocupa unas diecisiete veces menos. Lo
  guardado con versiones anteriores se sigue abriendo.

**Cómo migrar:** una `Scene` necesita `quality: Quality::default()`. Como la versión simple aparece justo a la distancia de
`with_far`, y antes esperaba a que todo el grupo estuviera lejos, puede hacer falta una distancia mayor. Un juego 2D no cambia.

## 0.17.0 (31/12/2026)
- `palamedes-render`: un juego puede hacer sus propias piezas mientras corre, como una calle con curvas o el muro de un patio.
  `Shape::polygon` suma una cara plana, y `Group::with_shape` la dibuja junto con las copias de los modelos, con las mismas luces
  y sombras.
- `Material` dice de qué son esas piezas: un color (`Material::plain`) o los materiales de un `.glb` (`Material::from_glb`), que
  se cargan con `Textures::add_material`.
- `Lamp::turn` gira las paredes que frenan la luz de un farol, para las calles que no van derecho.

**Cómo migrar:** un `Lamp` necesita `turn: 0.0`. Un juego sin faroles no tiene que cambiar nada.

## 0.16.0 (31/12/2026)
- `palamedes-render`: más luz en el 3D. `Scene::look` reúne lo que cambia el aspecto, y todo se puede apagar:
  - `Corners`: los rincones reciben menos luz de alrededor, y las cosas apoyan en el piso.
  - `Clouds` y `Haze`: sombras de nubes que se mueven, y bruma que se queda cerca del piso.
  - `glow`: lo que brilla desparrama luz alrededor.
  - `exposure`, `contrast`, `saturation` y `vignette`: brillo, contraste, color y esquinas oscuras.
- `Scene::lamps`: miles de luces chicas cerca del piso, como las de una calle. `Lamp::walls` dice dónde las frenan las paredes.
- Los materiales con emisión de un `.glb` brillan. `Instance::lit` los prende y apaga en cada copia.
- `Sun::ground`: el color de la luz que devuelve el piso. Las sombras tienen el borde más suave.

**Cómo migrar:** una `Scene` necesita `lamps: vec![]` y `look: Look::default()`, y un `Sun`, `ground`: con el mismo color que
`ambient`, la luz de alrededor queda pareja. Una `Instance` escrita campo por campo necesita `lit: 1.0`; con `Instance::new` no
hay que cambiar nada. Si un modelo ya traía emisión, ahora se ve: se apaga con `.lit(0.0)`. Un juego 2D no cambia.

## 0.15.0 (31/12/2026)
- `palamedes-platform`: `Storage` guarda y lee textos entre una partida y otra: en la carpeta del usuario en PC, y en el
  navegador en web.
- `palamedes-render`: `Sprite::sized` y `Sprite::colored` cambian el tamaño y el color al dibujar. Con una imagen de un píxel
  blanco sale cualquier rectángulo, y con una tipografía blanca, textos de cualquier color. `Font::weighted` elige el grosor
  de una tipografía variable. `Color::WHITE` y `Color::with_alpha`.
- `palamedes-core`: una partida grabada ocupa como mucho 64 MB en fotos del estado. Pasado eso, guarda la mitad y las saca
  cada el doble de tiempo. `Entities::clean` tarda según lo que cambió, y no según cuántas entidades hay.
- `palamedes-cli`: de las marcas con grabaciones de más de 10 MB, se conservan sólo las dos últimas grabaciones.

**Cómo migrar:** `Session::recording` ahora devuelve la grabación y no una referencia: donde se guardaba con `.clone()`, ya no
hace falta. Un `Sprite` escrito campo por campo necesita `size: None` y `color: Color::WHITE`. Con `Sprite::new` no hay que
cambiar nada.

## 0.14.0 (31/12/2026)
- `palamedes-render`: 3D. `Frame::scene` dibuja modelos `.glb` con un sol, sombras y bruma, debajo de los sprites. Los
  modelos se cargan con `Model::from_glb` y `Textures::add_model`. `Scene::pick` dice qué hay bajo el mouse.
- `palamedes-platform`: `Mouse::scrolled`, la ruedita.
- En modo desarrollo, un clic también selecciona copias de una escena.
- `examples`: `town`. El CI lo compara en el navegador con la captura de PC.

**Cómo migrar:** un `Frame` escrito campo por campo necesita `scene: None`. Con `Frame::new` no hay que cambiar nada.

## 0.13.0 (31/12/2026)
- `palamedes-render`: textos. `Font` carga cualquier TTF u OTF, o la tipografía pixelada que trae el motor, y convierte
  cada texto en sprites. Mide, centra y corta en líneas.
- La plantilla de `palamedes new` muestra cuántas monedas se juntaron.
- `examples`: `text` y `lights`. El CI los abre en un navegador y los compara con la captura de PC.
- Se sacó la feature `unbatched`, que servía sólo para medir.

**Cómo migrar:** no hay que cambiar nada. Las letras propias de un juego siguen andando.

## 0.12.0 (30/12/2026)
- `palamedes-cli`: `palamedes publish` deja en `publish/` el juego listo para pasárselo a alguien: una página que se
  abre con doble clic, un zip para sitios como itch.io, y los programas para Windows y Linux.

**Cómo migrar:** no hay que cambiar nada en el juego. Instalar el `palamedes` de esta versión y tener Docker.

## 0.11.1 (30/12/2026)
- `palamedes-render`: las luces vuelven a andar en el navegador. Con la `0.11.0`, un juego con luces queda en negro.

**Cómo migrar:** no hay que cambiar nada.

## 0.11.0 (30/12/2026)
- `palamedes-render`: `Lighting::bloom` desparrama alrededor lo que está muy iluminado, y `Lighting::vignette` oscurece
  las esquinas. Lo que va en `Frame::unlit` no cambia.

**Cómo migrar:** crear las luces con `Lighting::new(ambient, lights)`. Sin `bloom` ni `vignette`, todo se ve como antes.

## 0.10.0 (30/12/2026)
- `palamedes-platform`: botones del mouse. `Mouse::was_pressed` y `Mouse::is_down` reciben un `MouseButton`, igual que
  las teclas. Con las herramientas de desarrollo abiertas, los clics seleccionan objetos y no llegan al juego.

**Cómo migrar:** no hay que cambiar nada.

## 0.9.0 (30/12/2026)
- `palamedes-cli`: `palamedes new <nombre>` crea un juego chico que ya corre en PC y web, con la versión del motor
  fijada. Si la carpeta ya existe, conserva lo que tiene. Con `--engine <carpeta>` usa una copia local del motor.
- `agent/PALAMEDES.md`: cómo se usa el motor, para el agente. Viaja a cada juego nuevo, y sus ejemplos se compilan en
  los tests.
- `agent/skills/new-game`: entrevista opcional que arma los documentos de un juego.

**Cómo migrar:** no hay que cambiar nada.

## 0.8.0 (30/12/2026)
- `palamedes-platform`: sonido. `Sound::from_wav` carga un WAV, y `Game::ticked`, que se llama después de cada
  tick, recibe el `Audio` donde se reproduce. Si no hay placa de sonido, el juego sigue mudo. En web suena
  desde la primera tecla o el primer clic.
- `palamedes-core`: `Session::due` y `Session::tick`, para hacer algo después de cada tick.

**Cómo migrar:** no hay que cambiar código. En Linux, instalar `libasound2-dev` para compilar.

## 0.7.0 (30/12/2026)
- `palamedes-platform`: `Mouse`, con el lugar de la ventana que señala el jugador.
- `palamedes-render`: luces. `Frame::lighting` dice cuánta luz llega a todos lados y qué cosas alumbran, y
  `Textures::add_with_relief` hace que cada figura se ilumine del lado de la luz. Lo que va en
  `Frame::unlit` conserva sus colores en la oscuridad.

**Cómo migrar:** agregar el parámetro `mouse: &Mouse` a `Game::controls`, después del teclado, y crear los
`Frame` con `Frame::new(clear_color, camera, sprites)`. Sin `lighting`, todo se ve como antes.

## 0.6.0 (30/12/2026)
- `palamedes-core`: `Entities` e `Id`, el array de entidades por tipo, y `Random`, azar con semilla.
- `palamedes-platform`: `Game::draw` recibe también las perillas.
- `palamedes-render`: `Sprite::rotated` gira un sprite alrededor de su centro, sin salirse de la grilla del
  pixel art.

**Cómo migrar:** agregar el parámetro `tuning` a `Game::draw`, después de la simulación.

## 0.5.0 (30/12/2026)
- `palamedes-dev`: herramientas encima del juego para pausar, avanzar de a un tick, señalar un objeto,
  mover perillas y ver el estado. Se activan con la feature `dev` de `palamedes-platform`.
- `palamedes-core`: perillas (`Simulation::Tuning`), pausa y avance de a un tick en `Session`.
- `palamedes-render`: `Sprite::new` y `Sprite::tagged`, para poder señalar objetos.
- `palamedes-cli`: el programa `palamedes`. `palamedes dev` guarda perillas, valores fijados y marcas;
  `palamedes mcp` le da al agente la selección, el estado, las perillas, las marcas, la pausa, el avance y
  la captura; `palamedes check` verifica los valores fijados.
- `palamedes-platform`: `Game::tuning_file` dice en qué JSON se guardan las perillas. En modo desarrollo se
  graba siempre la partida, para las marcas.
- Hace falta Rust 1.95 o superior.

**Cómo migrar:**
- `Sprite { texture, position }` pasa a ser `Sprite::new(texture, position)`.
- `Simulation` pide un tipo `Tuning`, y `step` lo recibe como segundo parámetro. Si el juego no tiene
  valores para ajustar, usar `type Tuning = ();`.
- `Session::new` y `Session::recorded` reciben también las perillas.
- Las partidas grabadas con la `0.4.0` no se pueden abrir: hay que grabarlas de nuevo.

## 0.4.0 (30/12/2026)
- `palamedes-core`: ticks fijos, `Simulation`, `Interpolated`, `Session` y `Recording`.
- `palamedes-platform`: `run_game`, el trait `Game` y el teclado.
- `examples`: `character`, que graba y repite partidas.
- Los errores muestran su mensaje completo también cuando `main` termina con uno.

**Cómo migrar:** no hay que cambiar nada. `run` sigue igual, para lo que sólo dibuja.

## 0.3.0 (30/12/2026)
- Todos los sprites de un frame se dibujan con una sola orden, desde un atlas que arma el motor.
- `run` llama a una función en cada frame, con `FrameInfo`.
- `Camera::visible_size`.
- `examples`: `many_sprites`, con 10.000 sprites y un contador de frames.

**Cómo migrar:** en `run`, cambiar `frame` por `move |_| frame.clone()`, o por una función que arme el
frame. Las imágenes tienen que entrar juntas en una textura de 2048×2048.

## 0.2.0 (30/12/2026)
- Sprites con textura y transparencia, y cámara con zoom entero.
- `Image::from_png`.
- `examples`: `sprite`.
- Corregido: en web, el fondo titilaba al cambiar el tamaño de la ventana.

**Cómo migrar:** `run` y `save_capture` reciben las imágenes (`Textures::new()` si no hay), y `Frame`
suma `camera` y `sprites`.

## 0.1.0 (30/12/2026)
- `palamedes-render`: dibuja un color de fondo en una ventana o en una imagen en memoria.
- `palamedes-platform`: ventana y loop de eventos en PC y web, y captura a PNG sin ventana.
- `examples`: `clear_color`.
