# Decisiones

Cambios de arquitectura del motor, con fecha, motivo y alternativa descartada. El detalle de cómo
funciona cada parte está en `docs/ARQUITECTURA.md`.

## 01/01/2027

### Girar sobre el frente (`0.25.0`): decidido por Claude, a revisar por MNONM
El city builder suma molinos de viento, y una copia sólo sabía girar sobre la vertical: las aspas no podían dar vueltas.
- **Un segundo ángulo, `Instance::spin`,** alrededor del frente del modelo (+Z) y antes del otro giro. Alcanza para aspas, ruedas y
  ventiladores. **Descartado:** una rotación libre (un cuaternión), que pesa 16 bytes por copia en lugar de 4 y complica armar cada una,
  y guardar muchos modelos ya girados, que se ven a saltos.
- **Costo:** cada copia pesa 28 bytes en lugar de 24, y cada vértice calcula un giro más.

### Humo y fuego (`0.24.0`): decidido por Claude, a revisar por MNONM
MNONM pidió sumar al motor lo necesario para mejorar las llamas y el humo del city builder, que eran cuerpos enteros.
- **Bolas suaves que siempre miran al ojo** (`Scene::puffs`), como los sprites: muchas, una encima de la otra, hacen una columna de
  humo. **Descartado:** modelos transparentes, que hay que ordenar cara por cara, y un humo con volumen, que en cada píxel lee muchas
  veces y en WebGL2 no entra en una placa modesta.
- **El juego las mueve.** El motor no sabe cuándo nace ni cuándo se apaga cada una, y así sirven para fuego, polvo o vapor.
  **Descartado:** un sistema de partículas con emisores y curvas, que es mucho para lo que hoy se necesita.
- **La forma se calcula en la placa,** con un ruido. No hay que cargar ninguna imagen, y cambiando un número el humo se revuelve.
- **Se revisa «un vidrio o el humo siguen sin estar»** (`0.21.0`): el humo está, y va al final, ordenado de lejos a cerca. Un vidrio
  sigue sin estar.
- **Se cuentan un poco más cerca del ojo,** para que un techo no las corte con una línea. **Descartado:** suavizar ese corte leyendo la
  profundidad, que en WebGL2 choca con los bordes suaves. **Costo:** pueden asomar apenas delante de una pared que las tapa.
- **El fuego suma su luz y además resplandece, y el humo tapa ese resplandor.** Por eso son dos órdenes distintas a la placa.
- **Costo medido:** en una ciudad de 7.000 habitantes, a 1920×1080 en una RTX 3070 y en el navegador, tres incendios de 88 bolas cada
  uno suman 0,5 ms de placa de cerca y 0,1 de lejos.

### Terreno con relieve y lagos (`0.23.0`): decidido por Claude, a revisar por MNONM
MNONM pidió un terreno más realista para el city builder, con lagos, montañas y bosques, y aprobó las dos partes nuevas del motor.
- **El juego arma el terreno, y el motor sólo lo dibuja** (`Shape::ground`). Las alturas, los cortes y qué va en cada lugar son
  reglas del juego. **Descartado:** un terreno del motor con un mapa de alturas, que obliga a todos a la misma cuadrícula.
- **Hasta cuatro materiales por esquina, y se mezclan por lo claro de cada imagen.** La piedra asoma entre el pasto, en lugar de
  verse las dos a medias. **Descartado:** pintar capas con `Shape::paint`, que ilumina varias veces el mismo píxel.
- **Las imágenes se apoyan desde arriba.** En una pared vertical se estiran. **Descartado:** proyectarlas desde los tres lados, que
  lee el triple de imágenes. Una pared se hace con `Shape::polygon`.
- **El agua refleja el cielo y el sol, y no lo que la rodea.** **Descartado:** dibujar la escena otra vez desde abajo, que casi
  duplica el trabajo. Una ciudad se mira desde arriba, y ahí el reflejo de la orilla casi no se ve.
- **La orilla usa la profundidad que manda el juego en cada esquina.** **Descartado:** leerla de la pantalla, que en WebGL2 choca
  con los bordes suaves.
- **Se revisa otra vez «sin transparencias»:** el agua deja ver el fondo. Como lo pintado, va después de lo sólido y no se ordena.
  Dos lagos uno delante del otro no dan problemas, porque no se tapan en la pantalla.
- **Las olas se mueven con un tiempo que pone el juego** (`Water::time`): en pausa se quedan quietas.

### Pintar encima de las piezas del juego (`0.21.0`): decidido por Claude, a revisar por MNONM
MNONM pidió mejorar los caminos y el suelo del city builder. Faltaban líneas, manchas, y tierra que se pierda en el pasto.
- **Se revisa el límite «sin transparencias» del 3D, sólo para lo que se pinta (`Shape::paint`).** Va pegado a algo sólido, así que no hay
  que ordenarlo por distancia, que es lo caro y lo difícil de las transparencias. Un vidrio o el humo siguen sin estar.
- **El orden lo pone el juego:** el de los grupos y, adentro de uno, el de llegada.
- **A la misma altura que el piso, sin que parpadee.** La placa lo cuenta un poco más cerca del ojo. **Descartado:** que cada juego
  lo levante unos centímetros, que de lejos parpadea y de cerca se ve flotar.
- **Un color por esquina** (`Shape::shaded` y `paint`), y su transparencia viaja en un byte libre: un vértice pesa lo mismo.
- **Descartado:** proyectar calcomanías sobre la escena. Sirve para cualquier superficie, pero lee la profundidad en otro paso, y en
  WebGL2 eso choca con los bordes suaves.
- **Costo medido:** lo pintado se ilumina de nuevo, píxel por píxel. En una ciudad de 7.073 habitantes, a 1920×1080 en una RTX 3070,
  la placa trabaja cerca de 1 ms más por frame, contando también el pasto nuevo. Conviene no sumar de lejos lo que no se nota.

## 31/12/2026

### Música por capas (`0.22.0`): aprobada por MNONM, los detalles los decidió Claude
Ya la pidieron dos juegos, Ludo Magic y QuitaPenas. MNONM eligió las capas antes que un tema de un solo archivo.
- **Un tema es hasta ocho archivos que suenan juntos,** por ejemplo uno por instrumento. Así la música acompaña lo que pasa sin
  cambiar de tema. **Costo:** se descomprimen todas, también las que están en silencio, para que no se desfasen.
- **El juego dice qué quiere oír, y puede repetirlo en cada tick.** Si ya suena, sigue. No hay órdenes que se pierdan al cargar una
  partida o al volver atrás. **Descartado:** devolverle al juego un control por cada tema, que tendría que guardar y cuidar.
- **Se descomprime mientras suena, de a centésimas de segundo.** **Descartado:** hacerlo al empezar, como con los sonidos: una capa
  de 45 segundos ocupa 16 MB, y en el navegador frenaría el juego.
- **OGG Vorbis, sólo para la música.** Se revisa «sólo con WAV sin comprimir»: un tema de 45 segundos pesa 8 MB en WAV y menos de 1
  en OGG. **Descartado:** MP3, que agrega un silencio al principio y al final, y el bucle se corta.
- **Se nombra `symphonia` en `palamedes-platform`.** `kira` ya la traía y ya lee los WAV con ella: se suman sus partes para OGG y
  Vorbis. Hace falta porque en web `kira` sólo sabe leer un archivo entero.

### Modelos con relieve, manchas e imágenes que brillan (`0.20.0`): decidido por Claude, a revisar por MNONM
MNONM vio planos los modelos del city builder y pidió volumen, detalles y mejores texturas.
- **Se revisa «no se sumó relieve en las imágenes de los modelos»** (`0.16.0`). De lejos no se nota, pero ese juego se mira también
  a 60 metros, y ahí una pared lisa parece de cartón.
- **Todo sale del `.glb`, con lo que el formato ya define.** El juego no agrega código, y Blender lo exporta solo.
- **El relieve se orienta con una cuenta en cada píxel,** a partir de cómo cambian el lugar y la imagen. **Descartado:** mandar la
  dirección en cada vértice, que los hace pesar 4 bytes más a todos, también a los que no tienen relieve.
- **Las tres imágenes de un material van en la misma pila.** Sus números viajan en dos bytes que estaban libres: un vértice pesa lo
  mismo. **Costo:** cada imagen de relieve ocupa en la placa lo mismo que una de color, y comparten el límite de imágenes.
- **Una pared que le da la espalda al sol queda a la sombra aunque su relieve mire al sol.** Si no, aparecían brillos de noche.
- **Costo medido:** en una ciudad de 7.073 habitantes, a 1920×1080 en una RTX 3070, 0,1 a 0,25 ms más por frame. Incluye los
  detalles que se sumaron a los modelos.

### Más imágenes que las de una textura (`0.19.0`): aprobado por MNONM, los detalles los decidió Claude
QuitaPenas tiene diez personas con once expresiones y varios gestos cada una, y no entran en 2048×2048.
- **El atlas puede tener hasta ocho capas de 2048×2048.** Todos los sprites siguen saliendo en una sola orden, en el orden del
  juego. **Descartado:** una textura de 4096, que no todos los navegadores soportan y se vuelve a llenar, y varios atlas
  sueltos, que obligan a cortar el dibujo en muchas órdenes.
- **Con una sola capa, el shader lee una textura común, como antes.** En web una pila necesita dos capas como mínimo, y un juego
  chico pagaría una vacía. **Costo:** hay dos formas de leer, y se prueban las dos, también en el navegador.
- **Son ocho para cuidar la memoria:** cada capa ocupa 16 MB en la placa, y otro tanto el relieve.
- **Costo:** 4 bytes más por sprite. Las imágenes se siguen cargando todas al empezar.

### Dibujar más rápido y guardar más (`0.18.0`): pedido por MNONM, los detalles los decidió Claude, a revisar
MNONM vio bajar los FPS del city builder y pidió retocar el motor y sumar opciones de gráficos. Se midió primero, con el reloj de
la placa: el tiempo se iba en las esquinas de los modelos, no en los píxeles, y la ciudad se dibuja tres veces por frame.
- **Cada modelo tiene una segunda copia en la placa, sólo con lugares y sin repetidos,** para las sombras y los rincones. Una
  esquina de una caja son tres vértices, uno por cara, y ahí alcanza con uno. Junto con no dibujar lo que no se ve, las sombras
  tardan entre cinco y diez veces menos. **Costo:** cerca de un 30% más de memoria por modelo, y los rincones ven cada triángulo plano, también en un árbol redondeado.
- **Se cambia la regla de los grupos: con menos de 100 copias de un modelo, o si el grupo se ve a medias, las copias visibles se
  mandan en cada frame,** todas juntas. Con más, se sigue usando lo que la placa ya tiene. Así una ciudad pasa de 1.200 órdenes a
  unas 220, y el juego puede hacer grupos chicos sin pagar por eso. **Descartado:** que cada juego arme grupos de varios tamaños,
  como hacía el city builder. **Costo:** en esa ciudad, unos 250 KB por frame como mucho.
- **Se revisa «la versión simple se elige por grupo entero»:** ahora es por copia, porque esas copias se mandan igual.
- **La sombra usa el mismo modelo que se ve.** **Descartado:** el simple desde más cerca. Se probó, y un techo simple apenas más
  alto dejaba a oscuras el real.
- **Las opciones van en `Scene::quality` y no en `Look`:** `Look` es la intención del juego, y `Quality`, lo que aguanta cada
  computadora. **Descartado:** niveles como «alto» y «bajo» en el motor, porque qué se apaga primero depende de cada juego.
- **En web `Storage` comprime siempre.** Suma `miniz_oxide`, que `png` ya traía: no se descarga nada nuevo. **Descartado:**
  IndexedDB, que da más lugar pero obliga a esperar la respuesta, y cambia cómo guarda y abre cada juego. En PC sigue siendo un
  texto que se puede leer. **Costo:** un estado de 24 MB frena el juego 0,14 s al guardar.
- **Falta** probar todo esto en una computadora modesta.

### Piezas hechas por el juego (`0.17.0`): pedido por MNONM, los detalles los decidió Claude
MNONM quiere calles curvas, que no salen de piezas iguales. Aprobó sumar esta parte al motor.
- **El juego arma caras planas (`Shape`) y las pone en un grupo.** Siguen la regla de los grupos: se mandan una sola vez, y
  cambiar algo es rehacer el grupo. **Descartado:** doblar un modelo recto sobre una curva, que obliga a tener el modelo cortado en
  muchos pedazos y no sirve para patios con cualquier forma.
- **Sólo caras planas sin esquinas hacia adentro.** El juego parte las demás. **Descartado:** que el motor corte cualquier forma,
  que es más código y ningún juego lo necesita.
- **Los materiales salen de un `.glb`, igual que los modelos.** Así las calles y las casas comparten imágenes y luz.
- **Una línea del mouse las atraviesa.** El juego sabe mejor que una caja qué hay en cada lugar del piso.
- **Las paredes de un farol giran con él (`Lamp::turn`).** **Costo:** 4 bytes por farol.

### Más luz en el 3D (`0.16.0`): propuesto por Claude y aprobado por MNONM
A MNONM no le gustaba cómo se veía el city builder, y pidió mejorar luces y shaders. Aprobó cada paso mirando el antes y el después.
- **La sombra de los rincones se calcula en cada frame, con la mitad de los píxeles,** a partir de la distancia y la dirección de
  cada superficie. **Descartado:** pintarla en los modelos, que no sabe qué hay al lado. **Costo:** dibujar la escena una vez más
  y dos pasos sobre la pantalla: menos de 2 ms por frame en una RTX 3070, a 1920×1080.
- **El tono (brillo, contraste, color) se aplica al dibujar cada superficie.** **Descartado:** guardar la escena con más rango y
  corregirla al final, que necesita texturas que no todos los navegadores permiten.
- **Los faroles se dibujan vistos desde arriba en una imagen de 1024×1024,** y cada superficie la consulta. Así puede haber
  miles. **Costo:** no dan sombra. El juego dice dónde están las paredes (`Lamp::walls`), con un rectángulo por farol.
- **Lo que brilla usa la emisión del `.glb`, y cada copia lo prende o lo apaga.** No suma peso: viaja en un byte que estaba libre.
- **Las nubes y los bancos de bruma salen de una cuenta, sin imágenes.** El juego los mueve, para que respeten la pausa.
- **El borde de las sombras mezcla nueve lugares en lugar de cuatro,** porque con un sol que se mueve se notaban los saltos.
- **Todo se puede apagar por separado,** para las placas modestas. Falta medir en una.
- **No se sumó relieve en las imágenes de los modelos:** a la distancia de este juego, un ladrillo mide un píxel y medio.
  **Se revisa** si un juego mira de cerca.

### Lo que se sumó en la `0.15.0`: decidido por Claude, a revisar por MNONM
MNONM pidió avanzar sin consultarle y dejar las decisiones acá. Todo lo pide el city builder.
- **Guardar es `Storage`: textos con un nombre, y nada más.** El juego decide qué guarda y cuándo. En PC va a la carpeta de
  datos del usuario, y primero a un archivo aparte, para no perder lo anterior si se corta la luz. **Descartado:** que el motor
  guarde solo el estado de `Session`, porque cada juego tiene que poder abrir partidas viejas a su manera.
  **Costo:** en web el navegador da unos 5 millones de letras por sitio. Un estado más grande da un error, y el juego lo avisa.
  Alcanza con comprimir o con otro lugar del navegador (IndexedDB) cuando haga falta.
- **Se declara `web-sys`,** que ya estaba aprobado y que `winit` ya traía. No se suma ningún crate nuevo.
- **Un sprite puede tener otro tamaño y otro color.** Con un píxel blanco se dibujan paneles, barras y botones sin sumar una
  interfaz al motor. **Descartado:** una textura por cada color y tamaño, que llenaba el atlas, y sumar paneles y botones al
  motor, que conviene decidir cuando los pida un segundo juego. **Costo:** 12 bytes más por sprite.
- **Una tipografía variable elige su grosor (`Font::weighted`).** **Descartado:** un archivo por grosor. Se activa una parte de
  `ab_glyph` que estaba apagada.
- **Las partidas grabadas tienen un tope de 64 MB en fotos.** Un estado de varios MB por segundo llenaba la memoria. Al llegar
  al tope queda una foto de cada dos. **Costo:** en partidas largas se sabe con menos precisión cuándo se desvió una repetición.
- **De las marcas grandes quedan dos grabaciones,** como pidió MNONM. La nota, la captura y el estado quedan siempre.
- **No se sumaron modelos hechos por código.** Las calles, zonas y vistas salen de piezas de Blender en una grilla.
  **Se revisó** en la `0.17.0`, por los caminos con curvas.

### Cómo se dibuja el 3D
MNONM pidió avanzar sin consultarle y ver un informe al final. Lo decidió Claude, y **MNONM lo aprobó el mismo día, después de
probarlo en su PC:**
- **Lo quieto va en grupos (`Group`) que se mandan a la placa una sola vez.** Cambiar algo es rehacer su grupo.
  **Descartado:** mandar todo en cada frame, como los sprites, que con 100.000 copias son 2,4 MB por frame.
- **Todas las imágenes de los modelos miden 512×512 y van en una textura con capas.** Así se repiten sin costuras y cada
  modelo sale en una orden. **Descartado:** el atlas, que no puede repetir, y una textura por material, que multiplica las
  órdenes. **Costo:** 1,4 MB de placa por imagen, y 250 como máximo.
- **Una versión simple por modelo (`with_far`), que se elige por grupo entero.** **Descartado:** elegir por copia, que obliga a
  mandar las copias en cada frame.
- **Un sol con sombras,** en un cuadrado alrededor de lo que mira la cámara. El génesis las dejaba para cuando un juego las
  pidiera, y la casa aprobada por MNONM las necesita. **Costo:** dibujar todo dos veces.
- **Bordes suaves con cuatro muestras por píxel.** **Costo:** más memoria y trabajo de la placa. En una RTX 3070 no se nota; falta una placa modesta.
- **Los modelos se cargan con `Textures`,** para no cambiar cómo arrancan los juegos que ya existen.
- **Las imágenes de un `.glb` son PNG,** que el motor ya lee. **Descartado:** JPEG, que pesa menos pero suma un crate.
- **Con escena no hay luces 2D:** es un error, no se ignora.

### El motor es público, en un repo nuevo que empieza en la `0.13.0`
- **Motivo:** los juegos lo instalan sin credenciales, y otros pueden leerlo y usarlo. No hay soporte ni promesa de
  estabilidad.
- Las versiones anteriores quedan en el repo privado de antes.
- **Elegido por MNONM.** **Descartado:** abrir el repo de antes, con todo su historial.

### El motor lleva licencia `MIT OR Apache-2.0`
- **Motivo:** es lo habitual en Rust, y permite usarlo en cualquier juego, también comercial.
- El logo queda afuera, con los derechos reservados, porque es la identidad del proyecto.
- **Elegido por MNONM.** **Descartado:** sólo MIT, que no dice nada de patentes, y sólo Apache 2.0, que no se puede combinar con GPLv2.

## 30/12/2026

### El 3D sigue usando sólo WebGL2 en web
- **Motivo:** alcanza para muchas copias de pocos modelos, con profundidad y una luz, y hay un solo camino que probar.
- **Elegido por MNONM.** **Descartado:** WebGPU, que permite calcular en la placa pero obliga a mantener dos caminos.

### La luz del 3D se calcula en espacio lineal, y el 2D queda como está
- La escena 3D se convierte a sRGB al final, y el 2D se dibuja encima.
- **Elegido por MNONM.** **Descartado:** pasar todo a lineal, que cambia cómo se ven los juegos ya hechos.

### Los modelos 3D son glTF (`.glb`), con el crate `gltf`
- Primero sólo modelos quietos. El crate se suma cuando el juego lo use.
- **Elegido por MNONM.** **Descartado:** OBJ, que es más simple pero no trae animaciones.

### El primer juego 3D es un city builder
- **Motivo:** casi todo está quieto y en grilla, así que no pide animación de personajes ni física.
- **Elegido por MNONM.** **Descartado:** `arena` en 3D, que aísla mejor las fallas del render pero rehace un juego congelado.

### Escenas, transiciones y triggers nacen en el juego
- Pasan al motor cuando un segundo juego los necesite.
- **Elegido por MNONM.** **Descartado:** ponerlos ya en el motor, que es diseñarlos sin saber qué hace falta.

### El hito 9 se cierra con una salvedad
- El agente leyó también el código de `arena`, así que se midió la velocidad y no si la guía alcanza sola.
- **Elegido por MNONM:** el agente del próximo juego usa sólo la guía, sin mirar los juegos anteriores.

### Los lugares de las entidades muertas se reusan, y nadie cambia de lugar
- **Motivo:** encontrar a una entidad por su ID es directo, y el orden no cambia cuando otra muere.
- **Descartado:** mover la última al hueco (recorre más rápido, pero cambia el orden y necesita otra
  tabla).

### El azar usa PCG32, escrito en el motor
- **Motivo:** es corto, conocido y da lo mismo en PC y web. Su estado se guarda con la partida.
- **Descartado:** sumar una librería.

### Un solo servidor local, que abre la persona o el agente
- **Motivo:** quien no usa la consola no tiene que abrir nada, y se puede guardar sin el agente. Varias
  sesiones comparten el mismo servidor.
- **Descartado:** que cada sesión del agente fuera su propio servidor (chocarían entre sí).

### MCP por entrada y salida estándar, no por HTTP
- **Motivo:** Claude Code abre el programa solo, y el servidor local habla un único protocolo.
- **Descartado:** publicar MCP por HTTP (obliga a tener el servidor abierto antes que Claude Code).

### El protocolo vive en `palamedes-dev`, sin las herramientas
- **Motivo:** el juego y el programa comparten los mismos tipos, y `palamedes-cli` no compila `wgpu` ni
  `egui`. Las herramientas quedan detrás de la feature `tools`.
- **Descartado:** un crate aparte sólo para el protocolo.

### Las perillas se guardan con un botón
- **Motivo:** probar un valor no pisa el que ya andaba.
- **Descartado:** guardar al soltar la perilla.

### Una marca guarda la partida desde el inicio
- **Motivo:** se puede repetir hasta el momento exacto.
- **Descartado:** guardar sólo los últimos segundos (puede faltar la causa).

### Se suman `ewebsock`, `rmcp`, `tokio` y `axum`
- **Motivo:** WebSocket igual en PC y web, y el SDK oficial de MCP. Un juego publicado no incluye ninguna.
- `rmcp` va sin `chrono`, que tiene un aviso de seguridad abierto (RUSTSEC-2026-0543).
- `serde_json` suma `preserve_order`, para no reordenar los archivos de datos al guardar.

### Las herramientas de desarrollo van encima del juego, en su misma ventana
- **Motivo:** funciona igual en PC y web, y el juego se ve a su tamaño real.
- **Descartado:** el juego en un sector, al estilo Unity (se ve más chico y cambia cuánto mundo entra), y
  ventanas aparte (en la web es bastante más trabajo).

### Los cambios de perillas se graban con su tick
- **Motivo:** la repetición da lo mismo aunque se ajusten valores mientras se juega.
- **Descartado:** cortar la grabación al mover una perilla.

### Se suman `egui-wgpu` y `egui-winit`
- **Motivo:** son los conectores oficiales de `egui`, y usan las mismas versiones de `wgpu` y `winit`. Sólo
  entran con la feature `dev`.
- **Descartado:** escribirlos nosotros.

### El inspector de estado usa el JSON del estado, sin `bevy_reflect`
- **Motivo:** todo estado ya se puede convertir a JSON para grabar partidas.

### El motor se desarrolla en el servidor, y los juegos en la PC de MNONM
- **Motivo:** el agente tiene que estar en la misma máquina que el juego para leer lo que MNONM señala.
- **Más adelante:** ver si el agente del servidor puede trabajar en la PC por SSH.

### Una partida grabada guarda una foto del estado por segundo
- **Motivo:** dice cuándo se desvió una repetición, no sólo que terminó distinto.
- **Descartado:** guardar sólo el estado inicial y las acciones.

### Los arrays con IDs y el azar con semilla esperan al hito 6
- **Motivo:** con un solo personaje nadie los usa. Nacen con los enemigos de `arena`.

### La simulación recibe acciones, no teclas
- **Motivo:** cualquier origen (teclado, joystick, agente) produce lo mismo, y las partidas grabadas no
  dependen de los controles.
- **Descartado:** pasar las teclas crudas, que ata la lógica al teclado.

### El motor arma el atlas al arrancar
- **Motivo:** agregar un sprite es agregar un archivo, sin pasos que puedan quedar desactualizados.
- **Descartado:** una herramienta que lo arme antes de compilar. Se puede sumar sin cambiar los juegos.

### `run` recibe una función por frame, no un frame fijo
- **Motivo:** hace falta para que algo se mueva, y el loop fijo del hito 4 se apoya en ella.

### El contador de frames vive en los ejemplos
- **Motivo:** es una herramienta de desarrollo. El motor tendrá su panel con `egui` en el hito 5.

### Se sacó la feature `unbatched`
- Dibujaba un sprite por orden, sólo para medir cuánto ahorra agrupar. El resultado está en `docs/MEDICIONES.md`.

### Los textos son del motor, y las letras salen del TTF
- **Motivo:** los dos juegos escribieron sus letras, y agregar una tipografía tiene que ser copiar un archivo.
- **Elegido por MNONM.** **Descartado:** una imagen por tipografía y tamaño, que hay que volver a generar cada vez.
- **`ab_glyph`:** trae menos librerías que `fontdue`, pesa casi lo mismo en la web (unos 57 KB) y `winit` ya la usa en Linux.
- **Jersey 10 viene incluida,** con licencia SIL Open Font 1.1.

### El CI abre la web y la compara con la captura de PC
- **Motivo:** la 0.11.0 compilaba bien y se veía negra en el navegador.
- **Descartado:** fallar sólo si la imagen es negra, que deja pasar otros errores.

### El pixel art se dibuja directo, ya ampliado
- **Motivo:** el movimiento avanza de a un píxel real, que es lo que aprovecha la interpolación.
- **Descartado:** dibujar en una imagen chica y estirarla entera.

### El juego entrega todas las imágenes antes de abrir la ventana
- Se juntan en `Textures`, y el motor las sube cuando la GPU está lista.
- **Motivo:** el juego no tiene que saber que en web la GPU tarda en responder.
- **Se revisa** cuando haya carga de assets por HTTP o un juego necesite sumar imágenes en marcha.

## 29/12/2026

### Claude escribe todo el código y MNONM define la arquitectura
- **Motivo:** a MNONM le interesa definir cómo funciona el motor por dentro, no escribirlo a mano.
- **Descartado:** el reparto original, con `palamedes-core` y el render escritos por MNONM.

### Entidades en arrays por tipo, con enganches de un solo nivel
- **Motivo:** es simple, y el estado es fácil de leer, guardar y comparar.
- **Descartado:** ECS (maquinaria sin uso en `arena`) y árbol de objetos.

### Todo nace y muere al final del tick
- **Motivo:** el resultado no depende del orden en que se recorren las entidades.
- **Descartado:** borrar en el momento.

### Interpolar al dibujar, con `move_to` y `teleport_to`
- **Motivo:** movimiento fluido a cualquier frecuencia. El umbral de distancia sólo avisa.
- **Descartado:** dibujar el último tick, y decidir la interpolación por distancia.

### El render dibuja sobre un destino, sin saber cuál es
- **Motivo:** la captura y la ventana usan el mismo código.
- **Descartado:** un camino aparte para capturas.

### Los colores pasan a la pantalla sin convertirse
- La ventana y la captura usan formatos de 8 bits que no son sRGB: `rgb(38, 70, 83)` da esos bytes
  exactos en PC y web.
- **Motivo:** es lo que se espera en pixel art, y evita diferencias entre plataformas.
- **Costo:** las transparencias se mezclan en sRGB, y la luz del 3D necesita espacio lineal. Se revisa
  al empezar el 3D.

### Las luces 2D entran antes que el 3D
- **Motivo:** las pide `arena`, que se ve oscuro y con antorchas. El génesis las dejaba para un juego 3D.
- **Elegido por MNONM:** un mapa de luz con relieve en los sprites.
- **Descartado:** el mapa de luz sin relieve, y calcular las luces en el shader de sprites, que pone un tope de
  luces por frame.
- **Costo:** se multiplica en sRGB, sin espacio lineal. En pixel art se ve bien, y evita convertir colores.

### El resplandor y las esquinas oscuras son parte de la luz
- **Motivo:** los pide `ludo-magic-survivors`. Aprobado por MNONM.
- `Lighting` tiene dos números, `bloom` y `vignette`. No tocan `Frame::unlit`, para que los textos sigan nítidos.
- **Descartado:** que cada juego traiga sus shaders. Los juegos verían WGSL, y habría que probar cada uno en web.
- **Costo:** con `bloom` hay tres pasos más por frame, sobre una textura chica.

### El sonido sale de una lista de eventos de cada tick
- La simulación deja en su estado lo que pasó en el tick, y `Game::ticked` lo traduce a sonidos.
- **Motivo:** no se pierde nada aunque un frame junte varios ticks o pasen dos cosas a la vez. `sim` sigue sin
  saber que hay sonido.
- **Elegido por MNONM.** **Descartado:** comparar el estado de antes con el de ahora y deducir qué pasó.
- **`kira`, sólo con WAV sin comprimir:** los otros formatos agrandan la versión web. La música se revisó: va en OGG.
- **El mismo sonido, una vez por frame y hasta cuatro a la vez:** más sólo suman volumen.

### Un juego nace con `palamedes new`, desde una plantilla que ya corre
- **Motivo:** el agente arranca con algo que funciona, y el tiempo del hito 9 mide hacer el juego, no armar carpetas.
- **Elegido por MNONM:** no depende del skill `new-game`, que es una ayuda aparte para armar la idea.
- **Descartado:** una carpeta para copiar a mano, y partir de `arena`, que arrastra reglas de otro juego.
- **El CI crea un juego y lo compila,** para que la plantilla no quede vieja.

### `palamedes publish` compila para Windows y Linux en un contenedor
- **Motivo:** un programa de Linux sólo abre en sistemas tan nuevos como el que lo compiló, así que se compila en uno
  viejo (Ubuntu 22.04). El mismo contenedor trae MinGW, y no hay que instalarlo en la PC.
- **Cómo:** usa el Rust de la PC. El contenedor no tiene red ni credenciales, y sólo puede escribir en `target/publish`.
- **Descartado:** compilar directo en la PC, y GitHub Actions (hay que subir el código, y gasta minutos del plan).

### La página que se abre con doble clic lleva todo adentro
- **Motivo:** el navegador no deja que una página abierta desde el disco lea otros archivos.
- **Costo:** pesa un tercio más que sus partes, y depende de cómo escribe `wasm-bindgen`. Si cambia, da un error en
  lugar de una página que no anda.
- **Descartado:** sumar librerías para base64 y zip (lo primero es corto, y lo segundo lo hace el programa `zip`).

### En web se usa sólo WebGL2
- **Motivo:** todos los navegadores pasan por el mismo camino. Coincide con los límites del génesis.
- **Descartado:** WebGPU cuando esté disponible.

### Crates aprobados fuera de la lista del génesis
- `pollster`, `wasm-bindgen-futures`, `console_error_panic_hook` y `png`. También se aprobaron
  `wasm-bindgen` y `web-sys`, que por ahora no hizo falta declarar.
