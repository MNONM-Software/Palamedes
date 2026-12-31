# Retrospectiva de los hitos 1 a 9

Escrita el 30/12/2026, después de `arena` y de Ludo Magic survivors. Los números están en `MEDICIONES.md`.

## Qué funcionó
- **La premisa de velocidad.** Ludo pasó de la idea a algo jugable en 53 minutos, y a terminado en 3 h 10 min activas.
- **`sim` separada de `app`.** En los dos juegos permitió jugar cientos o miles de partidas sin ventana, para emparejar.
- **Una sola orden de dibujo.** Los 10.000 sprites no se notan, y las luces cuestan poco.
- **El motor no conoce a los juegos.** Un juego de acción y uno de mesa usan lo mismo, sin casos especiales.

## Qué falló
- **La 0.11.0 salió con la pantalla negra en el navegador.** El CI compilaba la web, pero no la abría.
  Desde esta limpieza la abre y la compara con la captura de PC (`tools/check_web.sh`).
- **La guía no se probó sola.** El plan de Ludo mandaba leer `arena`.
- **Los dos juegos escribieron lo mismo por su cuenta:** letras, y pasar el mouse a unidades del mundo.
- **Un PR de `arena` se mergeó a otra rama**, y el balance del hito 8 no llegó a `main` hasta el #7.
- **Las aprobaciones de los hitos 6 y 7 no quedaron anotadas.**

## Estado del código
Sin tareas anotadas pendientes ni avisos de clippy desactivados.

## Qué se repitió, y podría pasar al motor
La regla del génesis es mudarlo cuando un segundo juego lo necesita.

| Pieza | `arena` | Ludo |
|---|---|---|
| Letras | Mayúsculas, sin tildes | Dos tipografías, tildes y Ñ |
| Mouse en unidades del mundo | Guarda la cámara y el tamaño del último frame | Igual |
| Partidas sin ventana en varios hilos | `balance` | `balance` |
| Sonido de fondo en bucle | No lo usa | Encadena el sonido a mano |
