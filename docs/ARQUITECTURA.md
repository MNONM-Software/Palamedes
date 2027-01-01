# Arquitectura de Palamedes

Documento vivo con lo que se va charlando sobre la arquitectura del motor. No reemplaza a `GENESIS.md`:
si algo de acá choca con el génesis, manda el génesis hasta que MNONM decida cambiarlo.

Cada punto está en una de tres secciones:
- **Decidido por MNONM:** lo dijo o lo aceptó.
- **Propuesto, sin decidir:** ideas que surgieron en la charla y que MNONM todavía no aprobó.
- **Abierto:** preguntas sin respuesta.

Última actualización: 31/12/2026: luz de las escenas 3D, aprobada por MNONM.

## Decidido por MNONM

### Escenas
- **Escenas, transiciones y triggers nacen en el juego**, y pasan al motor cuando un segundo juego los necesite
  *(elegido por MNONM)*. Lo que sigue describe cómo van a funcionar cuando lleguen al motor.
- Al principio las escenas se van a armar sobre todo con prompts.
- MNONM tiene que poder navegar entre escenas con un botón o una lista desplegable, sin acordarse de
  los nombres de todas.
- Las escenas se pueden etiquetar, y la lista se puede filtrar y buscar por etiquetas.

### Transiciones
- MNONM quiere ver las transiciones entre escenas de forma visual: cuándo se dan, qué las dispara y
  dónde se bifurca el flujo.
- Las transiciones son datos declarados (escena de origen, escena de destino y trigger) en un archivo
  de flujo que lee el motor. Así el grafo sale solo y no hay saltos escondidos en el código.
  *(Propuesta del asistente, aceptada en la charla.)*

### Triggers
- El motor trae triggers ya hechos, y cada juego puede crear los suyos, guardados en el juego.
- En el grafo, cada flecha muestra el nombre del trigger.
- Los triggers de un juego se arman combinando piezas que trae el motor. Siguen siendo datos, y al
  abrir uno en el grafo se ve qué chequea.
- El formato es JSON.
- Tiene que existir una salida para cuando las piezas no alcanzan: poder crear un trigger nuevo.
- Pasar de una escena a otra, o decidir una bifurcación, puede requerir que se cumplan varias
  condiciones o varios triggers a la vez.
- Si se cumplen varias transiciones al mismo tiempo, lo define el juego. Un juego puede permitir
  varias reglas distintas para el mismo caso.

### Eventos y condiciones
*(Propuesta del asistente, aceptada en la charla.)*
- Un trigger tiene dos clases de piezas:
  - **Evento:** algo que pasa en un instante ("murió el jefe"). Dos eventos casi nunca coinciden en el
    mismo tick, así que no se combinan con "y".
  - **Condición:** un estado que se puede consultar en cualquier momento ("tiene la llave A",
    "variable igual a").
- Cada transición es **un evento que la dispara más condiciones** combinadas con y, o y no. Ejemplo:
  muere el jefe, y tiene la llave, y no habló con el herrero.
- Una bifurcación es el mismo evento con varias flechas, cada una con sus condiciones.
- Cuando se cumplen varias flechas a la vez, el juego elige una **política que el motor conoce**, no
  código suelto: por prioridad, la primera declarada, al azar con pesos, o error.
- Por defecto, el motor lo marca como error al validar. El juego declara otra política si la quiere.
- Desde una escena no se va a dos destinos a la vez, salvo con escenas superpuestas (por ejemplo, un
  menú encima del nivel).

### Núcleo: entidades en arrays por tipo
*(Propuesta del asistente, aceptada en la charla.)*
- Cada tipo de entidad vive en su propio array (uno de enemigos, otro de balas). No se usa ECS ni un
  árbol de objetos al estilo de los GameObjects de Unity.
- El motor aporta el contenedor, con IDs de posición y generación. Cada juego define sus tipos.
- Una entidad se refiere a otra por su ID, nunca con una referencia directa. Si la otra murió, la
  generación no coincide y el ID no encuentra nada, aunque su lugar se haya reusado.
- El contenedor es `Entities<T>`. Los lugares de los muertos quedan vacíos y se reusan; los demás no se
  mueven. `spawn` y `kill` esperan hasta `clean`, que va una vez al final del tick.
- **Azar:** `Random`, con semilla. Va en el estado, y la misma semilla da siempre la misma partida.
- **Por qué:** es simple, y el estado es fácil de leer, guardar y comparar. Para `arena`, un ECS sería
  maquinaria sin uso.
- **Riesgo aceptado:** si un juego futuro combina muchos comportamientos, puede hacer falta sumar
  componentes, y migrar ese juego costaría trabajo.

### Jerarquía
*(Propuesta del asistente, aceptada en la charla.)*

Se separa en tres casos:
1. **Partes de una misma cosa** (el arma del jugador): campos del struct, con un desplazamiento. Se
   mueven y mueren con su dueño. Es el caso por defecto.
2. **Cosas independientes enganchadas** (una flecha clavada en un enemigo): un vínculo.
   - El hijo guarda a qué entidad está enganchado y su desplazamiento. El padre no guarda una lista de
     hijos.
   - Como el padre puede ser de cualquier tipo, la referencia es un `enum` que define cada juego.
   - En cada tick se mueven primero los padres y después se calcula la posición de los hijos.
   - Cada vínculo declara qué pasa si el padre muere: el hijo muere también o se suelta donde estaba.
   - **Un solo nivel:** algo enganchado no puede ser padre de otra cosa. Evita ciclos y problemas de
     orden.
3. **Árboles profundos** (esqueletos 3D, interfaz): una estructura propia, en un array con cada padre
   antes que sus hijos. No se construye hasta que un juego lo pida.

### Qué pasa dentro de un tick
*(Propuesta del asistente, aceptada en la charla.)*
- **Todo nace y muere al final del tick.** Durante el tick, todos ven el mismo conjunto de entidades y
  el resultado no depende de a quién le tocó primero.
- Cada `step(input)` tiene fases fijas:
  1. **Decidir:** se leen los inputs y cada entidad elige qué hacer.
  2. **Mover:** primero los padres, después los enganchados.
  3. **Detectar choques:** se arma una lista de choques, sin modificar nada.
  4. **Aplicar:** se recorre la lista, se resta vida y se marcan los muertos.
  5. **Limpiar:** se borran los muertos, se resuelven los vínculos y se agregan las entidades nuevas.
  6. **Entregar eventos:** salen hacia sonido, efectos y transiciones de escena.
- Las fases viven en la `sim` de cada juego. El motor aporta el borrado diferido, y llama a `Game::ticked`
  después de cada tick.
- La lista de eventos es un `Vec` en el estado del juego, que se vacía al empezar cada tick, también cuando
  la partida está detenida.
- **Costos aceptados:** una entidad sin vida sigue en el array hasta la limpieza, y las reglas tienen
  que contemplarlo (dos balas en el mismo tick no cuentan dos muertes). Lo que nace en un tick empieza
  a moverse en el siguiente.

### Del tick a la pantalla
*(Propuesta del asistente, aceptada en la charla.)*
- La simulación va a 60 ticks por segundo y el dibujo, al ritmo del monitor. Se guardan las posiciones
  del tick anterior y del actual, y se dibuja un punto intermedio.
- **Costo aceptado:** dos posiciones por entidad y hasta un tick de demora (unos 16 ms).
- `sim` no sabe que existe una pantalla: `app` lee su estado, arma la lista de sprites y se la pasa al
  render.
- Un teletransporte no se interpola, y lo decide el código con dos operaciones: `move_to` y
  `teleport_to`, que pisa también la posición anterior.
- En modo desarrollo, un umbral de distancia avisa qué entidad saltó demasiado sin usar `teleport_to`,
  y en qué tick. *(El umbral fue idea de MNONM.)* No decide la interpolación, porque la distancia no
  distingue una bala rápida de un teletransporte corto.

### Cómo llega un sprite a la pantalla
- Las imágenes se copian a la GPU una sola vez, al arrancar. En cada frame viajan sólo la cámara y los
  datos de cada sprite: posición, tamaño, lugar en el atlas, giro y color.
- **El motor junta todas las imágenes en un atlas al arrancar** *(elegido por MNONM)*. Agregar un sprite
  es agregar un PNG, y el juego no se entera de que hay un atlas.
- Todos los sprites de un frame salen en **una sola orden de dibujo**, en el orden en que los da el
  juego.
- El atlas mide como mucho 2048×2048, también en PC: es lo que garantiza WebGL2. Si no alcanza, suma capas del mismo
  tamaño, hasta ocho *(aprobado por MNONM)*. Pasado eso tiene que fallar en la máquina de quien desarrolla y no en el
  navegador de un jugador. Con una sola capa es una textura común.
- **Se dibuja directo, ya ampliado** *(elegido por MNONM)*. El movimiento avanza de a un píxel real de
  la pantalla. Costo aceptado: dos sprites pueden quedar desalineados por una fracción de "píxel gordo".
- Una unidad del mundo es un píxel del arte. X va a la derecha e Y hacia arriba. La posición de un
  sprite es la de su centro.
- El juego pide cuánto mundo quiere ver como mínimo de alto, y el motor usa el mayor zoom entero que lo
  permite. Si la ventana no es un múltiplo justo, se ve un poco más de mundo, sin deformar. Si es más
  chica que ese mínimo, el zoom queda en 1 y se ve menos.
- Cada sprite se ajusta al píxel real más cercano, para que siga nítido en cualquier tamaño de ventana.
- **El giro respeta la grilla del pixel art** *(elegido por MNONM)*. El shader lo calcula por píxel del
  dibujo y no por píxel de la pantalla, así un sprite girado no tiene píxeles inclinados. Costo aceptado:
  las líneas de un píxel se cortan en algunos ángulos.

- **Tamaño y color** *(decidido por Claude, a revisar)*. `Sprite::sized` lo estira y `Sprite::colored` multiplica sus colores.
  Un píxel blanco sirve para cualquier rectángulo.

### Textos
*(Elegido por MNONM.)*
- `Font` es una tipografía con un tamaño y un color. Al cargarla, cada letra se dibuja una vez y entra al atlas. Un texto
  son sprites comunes, que salen en la misma orden de dibujo.
- Se carga desde el TTF u OTF. Las pixeladas llevan bordes duros y el tamaño para el que se dibujaron, por un número
  entero; las demás, bordes suaves y cualquier tamaño.
- `Font::weighted` elige el grosor de una tipografía variable.
- El motor trae Jersey 10. Una letra que falta se ve como un recuadro, para que no pase desapercibida.
- **Costos aceptados:** cada tamaño y color ocupa lugar en el atlas, y las letras no se acomodan de a pares (kerning).

### Luces con relieve
*(Elegido por MNONM.)*
- El juego da la luz de ambiente y una lista de luces, con lugar, altura, radio, color e intensidad. El motor
  no sabe si son antorchas o balas, ni las anima: el juego las cambia en cada frame.
- Cada imagen puede tener un **relieve**: otra imagen que dice hacia dónde mira cada píxel. Gira con el sprite.
- Un frame con luces se dibuja en pasos:
  1. Los sprites, a dos texturas a la vez: los colores y el relieve.
  2. Las luces, sumadas en una tercera, según la distancia y el relieve.
  3. Si hay resplandor (`bloom`), lo muy iluminado, a una textura chica que se desenfoca. Mide lo mismo con cualquier
     tamaño de ventana.
  4. Los colores multiplicados por la luz, más el resplandor y con las esquinas oscuras (`vignette`), a la pantalla.
  5. Lo que va sin luz (`Frame::unlit`): textos y llamas.
- Sin luces, los sprites van directo a la pantalla, como antes.
- La luz cambia de a un píxel del arte, igual que los dibujos.
- Lo plano recibe toda la luz a cualquier distancia. Lo inclinado gana o pierde según de qué lado viene.
- **Costos aceptados:** tres texturas del tamaño de la ventana y el doble de atlas. Las luces suman hasta el
  doble del color propio; lo que pase de ahí se pierde. No hay sombras proyectadas.

### Escenas 3D
*(Decidido por Claude y aprobado por MNONM el 31/12/2026. El motivo de cada parte está en `DECISIONES.md`.)*
- `Frame::scene` tiene la cámara, el sol, los grupos quietos, lo que se mueve y hasta dónde se ve. Los sprites van encima.
- Una unidad es un metro. X a la derecha, Y arriba y Z hacia quien mira: el piso es XZ.
- Un `.glb` puede traer muchos modelos, por nombre, que comparten imágenes. Un material que empieza con `tint` toma el color
  de cada copia.
- **Un frame con escena se dibuja en pasos:**
  1. Lo que el sol ve, a una textura de distancias de 2048×2048, o del tamaño que pida `Quality::shadows`: son las sombras.
  2. Los faroles (`Scene::lamps`), vistos desde arriba, a una imagen de 1024×1024 alrededor de lo que mira la cámara.
  3. Con `Look::corners`, la distancia y la dirección de cada superficie, con la mitad de los píxeles. De ahí sale cuánto
     cielo ve cada una, y otro paso le saca el ruido.
  4. La escena, con luz lineal y cuatro muestras por píxel. Acá entran las nubes, la bruma y el tono.
  5. Con `Look::glow`, lo que brilla va a una imagen chica y se desparrama en dos pasos.
  6. La conversión a sRGB con el resplandor y las esquinas oscuras, a la pantalla, y encima los sprites.
- **Lo que brilla** viaja en la transparencia de la imagen de la escena. El fondo no brilla.
- **Lo que no se usa no se calcula:** sin `corners`, sin `glow` y sin faroles, esos pasos no se hacen.
- **Qué se dibuja:** lo que está a la vista, y lo que está afuera si su sombra cae adentro. Cada copia que está lejos usa la
  versión simple de su modelo, también para su sombra. Lo elige `visible.rs`, que no habla con la placa.
- **Grupos:** la placa los recuerda mientras el juego los conserve. Por copia viajan 28 bytes, una sola vez. Si un grupo tiene
  menos de 100 copias de un modelo, o se ve a medias, las que se ven se juntan con las de otros grupos y viajan en cada frame: es
  más barato que una orden por grupo.
- **Dos copias de cada modelo:** una completa para la escena, y otra sólo con lugares para las sombras y los rincones.
- **Imágenes de un material:** hasta tres, el color, el relieve y lo que brilla, con las mismas coordenadas. El relieve se orienta en
  cada píxel, sin datos extra en los vértices. El color de los vértices multiplica al de la imagen.
- **Calidad:** `Scene::quality` cambia el tamaño de las sombras, las muestras por píxel, los píxeles de la escena y desde dónde
  se usan los modelos simples. Los sprites van siempre con todos los píxeles de la ventana.
- **Piezas del juego:** un grupo también puede llevar un `Shape`, con caras planas de cualquier forma sin esquinas hacia adentro.
  Se mandan una sola vez, en una orden por grupo, y no tienen versión simple. Sus materiales se cargan al empezar, con
  `Textures::add_material`.
- **Lo pintado en una pieza (`Shape::paint`):** va después de todo lo sólido, en el orden de los grupos. Se compara con la
  profundidad un poco más cerca del ojo, así puede estar a la misma altura que el piso, y no la escribe. La transparencia de cada
  esquina viaja en el byte libre de la normal: un vértice pesa lo mismo. No entra en las sombras ni en los rincones.
- **Terreno (`Shape::ground`):** sus esquinas pesan lo mismo que las otras y usan los bytes para otra cosa: cuatro materiales, cuánto
  hay de cada uno, el tinte y hacia dónde miran. Cada píxel lee sólo los materiales que tiene. Cuenta como sólido: da sombra.
- **Agua (`Shape::water`):** se dibuja al final y no da sombra. La profundidad que trae cada esquina decide cuánto se ve el fondo y
  dónde termina la orilla.
- **Humo y fuego (`Scene::puffs`, en `puffs.rs`):** van al final de la escena, de lejos a cerca. Cada una es un cuadrado que mira al ojo,
  con 28 bytes, y su forma sale de un ruido en la placa. Se comparan con la profundidad de su frente, y no la escriben. Las que brillan
  suman a la parte de la imagen que dice qué resplandece, y las otras la tapan: cada cambio entre unas y otras es una orden más.
- **Señalar:** `Camera3d::ray` da una línea desde el ojo, y `Scene::pick` la copia con nombre más cercana, según la caja que
  la contiene. Se calcula en el procesador. Las piezas del juego no cuentan.
- **Un juego 2D no paga nada:** sin modelos, esta parte no se crea.
- **Límites:** sin transparencias salvo lo pintado, el agua y el humo, un solo sol, sin animaciones. Los faroles no dan sombra. Una caja no sabe de patios ni
  huecos al señalar. En modo desarrollo, el lugar que muestra el panel es el de la pantalla 2D, no el del piso.
- **Trampa de `wgpu` en web:** una textura con 6, 12 o 18 capas se toma por un cubo y se ve negra. El motor agrega una.

### El juego es una función que el motor llama en cada frame
- Recibe cuánto tiempo pasó y el tamaño de la ventana, y devuelve qué dibujar. El loop fijo del hito 4
  se apoya sobre esto.
- Si la ventana no se puede dibujar (por ejemplo, minimizada), el motor deja de llamarla y vuelve a
  probar cada 100 ms, para no gastar procesador.

### La simulación recibe acciones, no teclas
*(Elegido por MNONM.)*
- Cada juego declara sus acciones en un struct propio ("moverse hacia", "disparar") y qué tecla dispara
  cada una. El motor lleva ese struct de la entrada al tick sin saber qué significa.
- El teclado, un joystick y el agente le hablan a la simulación de la misma manera, y las partidas
  grabadas siguen sirviendo si cambian los controles.
- Una tecla apretada y soltada entre dos ticks no se pierde: cuenta en el tick siguiente.

### El recorrido de un frame
1. El tiempo desde el frame anterior se suma a un acumulador.
2. Por cada sesentavo de segundo acumulado corre un tick. A 144 Hz hay frames sin ticks; a 30 FPS,
   frames con dos.
3. En cada tick, el juego traduce el teclado a acciones y la simulación avanza.
4. Lo que sobra del acumulador dice en qué punto entre dos ticks estamos, y con eso se interpola.

Después de una pausa larga corren 5 ticks como mucho y el resto se descarta: el juego se frena, pero no
se acelera al volver.

### Las piezas de un juego
- **Simulación** (`Simulation`): todo el estado y `step(acciones, perillas)`. Sólo usa `palamedes-core`.
- **Controles** (`Game::controls`): del teclado y el mouse a las acciones. El mouse llega en píxeles
  de la ventana, y el juego lo pasa al mundo con su cámara (`Camera::to_world`).
- **Dibujo** (`Game::draw`): del estado a los sprites. Recibe el estado sin poder modificarlo.
- Los valores interpolados (`Interpolated`) llaman a `start_tick` al empezar cada `step`, también si no
  van a cambiar.
- Si la ventana pierde el teclado, el motor suelta todas las teclas y los botones del mouse.

### Partidas grabadas
*(Elegido por MNONM.)*
- Guardan el estado inicial, las acciones de cada tick, cada cambio de perillas con su tick y una foto
  del estado por segundo.
- Al repetirlas, el motor dice en qué segundo se desvió. Llegar al tick exacto queda para el modo
  desarrollo.
- Grabar es opcional: `Session::recorded` en lugar de `Session::new`.
- **Las fotos ocupan 64 MB como mucho** *(decidido por Claude, a revisar)*. Al pasarse queda una de cada dos, y desde ahí se
  sacan cada el doble de tiempo. Las acciones se guardan siempre enteras, así que la partida se repite igual.

### Guardar entre partidas
*(Decidido por Claude, a revisar por MNONM.)*
- `Storage` guarda textos con un nombre. Un nombre lleva sólo letras, números, `-` y `_`: nunca es un camino a otra carpeta.
- En PC, cada juego tiene su carpeta en la de datos del usuario. Se escribe un archivo aparte y después se cambia por el
  anterior.
- En web usa `localStorage`, con unos 5 millones de letras por sitio. Va comprimido, con 15 bits en cada letra (`packing.rs`).

### Modo desarrollo: herramientas encima del juego
*(Elegido por MNONM.)*
- Una sola ventana, la del juego. Las herramientas se dibujan encima y se abren y cierran con la tecla
  a la izquierda del 1. Es igual en PC y web.
- Van en `palamedes-dev`, detrás de la feature `dev`. Sin ella, el juego no incluye nada de esto.
- **Pausa:** no corren ticks, pero se sigue dibujando el último, completo. "+1 tick" corre uno solo, con
  las teclas que estén apretadas.
- **Señalar:** el juego le pone nombre y número a cada sprite (`Sprite::tagged`). Un clic elige el de más
  arriba. El motor repite el nombre sin saber qué significa. Lo que no tiene nombre no se puede señalar.
- **Perillas** (`Simulation::Tuning`): los números que se ajustan jugando salen del código y vienen de un
  JSON del juego. No son parte del estado: `step` los recibe aparte.
- **Estado:** el panel lo muestra a partir de su JSON, sin código extra en el juego.
- **Saltos sin `teleport_to`:** el panel avisa si un `Interpolated<Vec2>` se movió más de 48 unidades en
  un tick. Mira una vez por frame y sólo con las herramientas abiertas.

**Falta:** señalar una zona, además de un objeto.

### La conexión con el agente
*(Elegido por MNONM.)*

```text
juego (PC o web) ──WebSocket──► palamedes dev ◄──WebSocket── palamedes mcp ◄──MCP── Claude Code
                                     │
                                     └─► escribe perillas, valores fijados y marcas
```

- **`palamedes dev`** es el único que toca los archivos. Hay uno solo por máquina, y sirve a la carpeta
  donde se abrió. Lo puede abrir la persona en una terminal.
- **`palamedes mcp`** lo ejecuta Claude Code. Se conecta al servidor y, si no hay, lo abre en segundo
  plano. Ése se cierra solo tras 60 segundos sin juego ni agente.
- **El juego** se conecta solo y reintenta cada 3 segundos. Nunca espera: lee lo que llegó una vez por
  frame. Si no hay servidor, el panel lo avisa y se puede seguir jugando.
- Las dos partes tienen que ser de la misma versión del motor. Si no, el error dice qué instalar.
- El agente pregunta y el juego contesta en el frame siguiente. Con la ventana o la pestaña oculta el
  juego no corre, así que a los 5 segundos el agente recibe un error que lo explica.
- **Seguridad:** escucha sólo en `127.0.0.1`. Rechaza las conexiones de páginas que no sean locales, y
  sólo escribe archivos JSON que ya existen dentro del proyecto, `pinned.json`, `marks/` y la captura en
  `target/`. Nunca lee ni escribe archivos ocultos, porque algunos definen comandos (`.mcp.json`), y al
  guardar sólo reemplaza un número por otro número o un sí/no por otro.
- **Lo que no cubre:** otro programa de la misma máquina, o una página servida desde ella, se puede
  conectar. Un token lo evitaría, a cambio de cambiar el protocolo. Sin decidir.

**Perillas:**
- El juego dice de qué archivo salen (`Game::tuning_file`). Al conectarse por primera vez usa los valores
  del archivo, aunque el programa se haya compilado con otros.
- Se arrastran, o se escriben con un clic. Lo escrito se aplica al terminar, no en cada tecla.
- Se guardan con un botón. Sólo se escribe lo que cambió, sin tocar el orden del resto.
- **Fijar** guarda el valor y lo anota en `pinned.json`, al lado del archivo. El agente no lo puede cambiar
  desde el juego. `palamedes check` falla si el archivo ya no coincide.

**Marcas:** "Mark this moment" pausa y pide una nota. Crea `marks/001/` con la nota, lo seleccionado, las
perillas, el estado, una captura sin las herramientas y la partida desde el inicio. Por eso en modo
desarrollo se graba siempre. Van a git, y se borran al resolverlas. De las grabaciones de más de 10 MB quedan las dos últimas.

### Publicar
*(Elegido por MNONM.)*

`palamedes publish` busca el juego (el único programa que usa `palamedes-platform`), revisa que estén las herramientas
y recién entonces compila, sin la feature `dev`:
- **Web:** `trunk` compila, y `publish.rs` mete el código y el programa dentro de una sola página. El zip lleva los
  archivos separados, con direcciones relativas.
- **Windows y Linux:** `cargo` corre en un contenedor. En Windows, sin la ventana de la consola.
- Compila en `target/publish`, aparte de lo de todos los días, y saca del programa la carpeta personal de quien compila.
- **No cubre:** Mac, la firma de los programas ni un ícono propio.

## Propuesto, sin decidir

### Navegador de escenas
- Mostrar cada escena con una miniatura (una captura), que el agente mantiene al día.

### Validación
- Validar el flujo y los triggers al cargar: una escena, un evento, una condición o un ítem que no
  existe es un error que se ve sin recompilar.

### Triggers propios en código (la salida de emergencia)
- El juego registra en Rust un evento o una condición nueva, con nombre y parámetros declarados.
- El JSON la usa por su nombre, y el motor chequea al cargar que exista.
- En el grafo se marca distinto, por ejemplo con otro color, para que se note que no está armada con
  piezas.

### Evitar que el agente reinvente lo que ya existe
MNONM planteó el riesgo: que el agente no sepa que ya hay una pieza para lo que necesita, cree la suya
y el código se vuelva un espagueti. Dijo que eso también es en parte responsabilidad de quien hace el
juego. Propuestas, ninguna decidida:
- Regla para el agente: intentar primero con piezas del motor, y si no alcanzan, dejar escrito por qué.
- Un catálogo de triggers y piezas que el agente pueda consultar (por ejemplo, por MCP).
- Un chequeo que avise cuando un trigger en código hace lo mismo que se podía armar con piezas.
- Que cada trigger en código necesite la aprobación de MNONM antes de entrar.
- Usarlo como señal: si varios juegos crean el mismo trigger en código, al motor le falta esa pieza.

## Abierto

### Choques con `GENESIS.md` a resolver
- **Herramientas visuales.** El génesis dice que una herramienta visual entra solo si es más rápida o
  más precisa que decírselo al agente, y que no es un editor tipo Unity. El navegador de escenas y el
  grafo de flujo parecen cumplirlo, pero conviene confirmarlo y decidir en qué hito entran.
