# Mediciones

## Hito 3: 10.000 sprites en movimiento
Ejemplo `many_sprites`, compilación optimizada, 1280×720 (en Firefox no se anotó el tamaño). El tiempo es el del procesador por frame: armar
la lista, preparar las órdenes y mandarlas. No incluye a la GPU.

| Dónde | Una orden para todos | Una orden por sprite |
|---|---|---|
| Chromium en el servidor, dibujando por software (30/12/2026) | 0,50 ms | 16,20 ms |
| PC de MNONM, Linux, monitor de alta frecuencia (30/12/2026) | 0,26 ms, 160 FPS | 1,89 ms, 165 FPS |
| PC de MNONM, Firefox (30/12/2026) | 0,58 ms, 164 FPS | 14,33 ms, **40 FPS** |

El servidor tiene placa de video, pero las sesiones del agente no tienen permiso para usarla. Por eso sus
FPS no se anotan, y en PC el dibujo por software también ensucia el tiempo de procesador.

En un monitor de 60 Hz, la versión agrupada de PC marca 60 FPS: el motor sigue la frecuencia de la pantalla.

**Conclusión:** agrupar baja el tiempo de procesador unas 7 veces en PC y unas 25 en web. En web es la
diferencia entre 40 FPS y la frecuencia completa del monitor.

## Hito 4: recompilar un cambio de lógica
Cambiar una constante de `examples/src/walker.rs` y volver a compilar `character`, sin optimizar, en el
servidor (30/12/2026). Tres veces cada uno, con el mismo resultado.

| | Tiempo | Límite del génesis |
|---|---|---|
| PC | 1,2 s | 5 s |
| Web, con `trunk` | 5,1 s | 10 s |

No incluye volver a abrir el juego en el mismo punto, que llega con el modo desarrollo. Hay que repetirlo
con `arena`, que va a tener bastante más lógica.

## Hito 5: recompilar con las herramientas de desarrollo
El mismo cambio de lógica, con la feature `dev`, en el servidor (30/12/2026). Tres veces cada uno; se
anota la más lenta.

| | Con toda la información de depuración | Sin la de las dependencias | Límite del génesis |
|---|---|---|---|
| PC | 1,8 s | 1,4 s | 5 s |
| Web, con `trunk` | 11,5 s | 9,2 s | 10 s |

Quedó la segunda opción, en `Cargo.toml`. En web el margen es chico: volver a medir con `arena`.

Con la conexión al agente (`ewebsock`), el mismo día y también tres veces, la más lenta en web fue de
8,2 s. No creció: la diferencia con 9,2 s es variación entre mediciones.

## Rotación: 10.000 sprites girados
`many_sprites` optimizado, 1280×720, antes y después de agregar `Sprite::rotated` (30/12/2026). PC de MNONM,
con una GTX 980. Tiempo del procesador por frame, sin incluir a la GPU: en PC, el rango de dos corridas; en
Firefox sin ventana, una lectura de cada una.

| Dónde | Antes | Después, sin girar | Después, todos girando |
|---|---|---|---|
| PC | 0,22 a 0,32 ms | 0,31 a 0,34 ms | 0,38 a 0,48 ms |
| Firefox | 0,53 y 0,67 ms | 0,53 y 0,87 ms | 0,67 y 0,77 ms |

**Conclusión:** girar los 10.000 cuesta cerca de 0,15 ms más en PC. En Firefox la diferencia es parecida a la
variación entre lecturas. Todas las lecturas de Firefox dieron 60 FPS.

## Luces: 10.000 sprites y 200 luces
`many_sprites` optimizado, 1280×720, con 200 luces de radio 60 en movimiento y sin ellas (30/12/2026). PC de
MNONM, con una RTX 3070. Mediana del tiempo del procesador por frame, sin incluir a la GPU, en dos corridas.

| | Sin luces | Con 200 luces |
|---|---|---|
| Procesador | 0,24 y 0,26 ms | 0,29 y 0,30 ms |
| FPS | 165 (una corrida dio 60) | 165 |

En web, lo mismo en Chromium sin ventana y en la misma PC, también en dos corridas:

| | Sin luces | Con 200 luces |
|---|---|---|
| Procesador | 0,42 y 0,38 ms | 0,47 y 0,60 ms |
| FPS | 60 | 60 |

**Conclusión:** en PC las luces cuestan cerca de 0,05 ms de procesador, y en web entre 0,05 y 0,2 ms. En los dos
casos se mantiene la frecuencia del monitor. Falta medirlo en una PC con gráficos integrados.

## Hito 9: el primer juego desde la plantilla
Ludo Magic survivors, hecho el 30/12/2026 desde `palamedes new`. Los tiempos salen de los registros de Claude Code. El
tiempo activo descuenta las pausas de más de 10 minutos, e incluye lo que tarda MNONM en probar y contestar.

| Etapa | Tiempo activo | Mensajes de MNONM |
|---|---|---|
| Entrevista y documentos | 33 min | 28 |
| Primera versión jugable | 20 min | 1 |
| Resto del juego | 2 h 17 min | 27 |
| **Total** | **3 h 10 min** | **56** |

- **De la idea a algo jugable: 53 minutos.** De la idea al juego terminado pasaron 7 h 20 min de reloj, con pausas.
- **Tokens:** unos 61 millones, 59 de ellos de caché leída. El detalle está en el `CONSUMO.md` del juego.
- **Lo que se le sumó al motor:** botones del mouse (0.10.0), y resplandor y esquinas oscuras (0.11.0). La 0.11.0 se veía
  negra en el navegador, y se corrigió en la 0.11.1.
- **Navegador:** se abrió en Chromium y en Firefox.

**No fue sólo con la guía:** el agente también leyó el código de `arena`, porque el plan del juego lo pedía. Mide la
velocidad de hacer un juego, pero no si la guía alcanza sola.

### Recompilar un cambio de reglas
Cambiar una constante de `sim/src/table.rs` y volver a compilar Ludo con la feature `dev`, en la PC de MNONM (30/12/2026).
Cuatro veces seguidas, sin otras compilaciones a la vez.

| | Las cuatro mediciones | Límite del génesis |
|---|---|---|
| PC | 1,5 s, 10,3 s, 1,7 s y 1,3 s | 5 s |
| Web, con `trunk` | 11,0 s, 7,1 s, 7,3 s y 7,4 s | 10 s |

Tres de cada cuatro entran en el límite. No se sabe por qué una de cada fue más lenta. Con otra sesión compilando a la vez,
PC tardó entre 4 y 20 s, y web entre 9 y 17 s.

## 3D: casas quietas (31/12/2026)
Ejemplo `town` en Chromium, 1280×720, Intel i7-8700. Cada casa lleva un árbol, y se dibuja también en las sombras.

| Casas | Procesador por frame |
|---|---|
| 10.000 | 0,6 ms |
| 100.000 | 0,8 ms |

El reloj del navegador es grueso: vale como orden de magnitud. Ahí se dibujó sin placa de video.

En PC, ventana de 1280×720, NVIDIA RTX 3070 y monitor de 165 Hz, que es el máximo posible:

| Casas | FPS promedio | Procesador por frame |
|---|---|---|
| 10.000 | 134, con una caída suelta a 25 | 0,42 ms |
| 100.000 | 165 | 0,25 ms |

La caída no aparece con diez veces más casas, así que no es por la cantidad. No se buscó la causa. **Falta medir** en una
placa modesta y, con placa, en el navegador.

## 3D: una ciudad con sombras y rincones, antes y después de la `0.18.0` (31/12/2026)
En Chrome, con una RTX 3070 y un i7-8700, a 1920×1080 y sin el tope del monitor. Una ciudad de un juego, con 2.895 edificios, en
pausa. El tiempo de la placa se midió con `EXT_disjoint_timer_query_webgl2`.

| | De cerca, `0.17.0` | De cerca, `0.18.0` | De lejos, `0.17.0` | De lejos, `0.18.0` |
|---|---|---|---|---|
| Frame entero | 13,5 ms (74 FPS) | 5,8 ms (172 FPS) | 11,3 ms (88 FPS) | 7,2 ms (139 FPS) |
| Placa: sombras | 3,0 ms | 0,2 ms | 2,0 ms | 0,4 ms |
| Placa: rincones | 2,1 ms | 0,3 ms | 1,8 ms | 0,4 ms |
| Placa: escena | 3,1 ms | 1,6 ms | 2,6 ms | 2,4 ms |
| Procesador | 2,8 ms | 1,2 ms | 2,8 ms | 1,9 ms |
| Órdenes | 1.322 | 206 | 1.193 | 225 |
| Triángulos | 5,9 millones | 1,1 millones | 3,7 millones | 2,2 millones |

**Qué ahorra cada opción,** en 3840×2160, sobre 5,7 ms de placa: sin sombras 0,6; sin rincones 0,8; sin bordes suaves 0,6; con el 75% de los
píxeles 1,2, y con el 50%, 2,1. **No se midió** en una placa modesta, donde los píxeles pesan más.

**Lo guardado en el navegador:** un estado de 23,6 millones de letras ocupa 1,36 millones, y guardarlo frena el juego 0,14 s.
