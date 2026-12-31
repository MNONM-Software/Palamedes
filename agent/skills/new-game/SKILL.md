---
name: new-game
description: Use when the user wants to start a new game, has a loose game idea to develop, or asks for the design documents of a game (juego nuevo, idea de juego, prototipo, guion, mecánicas, estilo de arte) to be built with Palamedes.
---

# Juego nuevo

Una entrevista que saca la idea de la cabeza de quien diseña y la deja en documentos. Con ellos, un agente que no
estuvo en la charla tiene que poder hacer el juego.

Acá no se escribe código: el resultado son los documentos aprobados. Se habla en el idioma de quien diseña.

Es una ayuda opcional. Un juego de Palamedes se puede crear sin esto, y nada del motor depende de estos
documentos.

## Antes de la primera pregunta
1. Leer [motor.md](motor.md): qué puede hacer Palamedes hoy y qué no.
2. Buscar un `ENTREVISTA.md` sin terminar en `prototypes/`, al lado de los otros juegos. Si está, resumirlo en dos
   líneas y seguir desde ahí.
3. Si ya contó una idea, esa es la primera respuesta: anotarla entera, marcar los temas que cubre y preguntar por
   lo que falta. Si no contó ninguna, la primera pregunta es que cuente todo lo que tenga, en el orden que salga.

## La entrevista

**Cada mensaje es:** una reacción de una línea a lo que contestó, y **una sola pregunta**. Nada más.

**La pregunta es abierta y va sin opciones.** Sale de lo último que dijo, con las palabras que usó: "¿Qué pasa en el
momento en que un fantasma te escucha?" sirve; "¿Qué mecánicas tiene?" no.

**Si contesta "no sé", "elegí vos" o algo muy vago:** ahí sí, dos o tres opciones concretas que se puedan imaginar
jugando, y cuál elegirías. Si lo deja en tus manos, se anota como decisión de Claude.

**Si pide algo que `motor.md` marca como que no está:** decirlo en ese mismo mensaje, con lo que costaría, y que la
pregunta sea qué hacer: cambiarlo, dejarlo para después o sumarlo al motor.

**Si dos respuestas chocan, o una regla necesita que cambies algo que dijo:** esa es la próxima pregunta.

**Después de cada respuesta,** anotarla en `prototypes/<nombre>/ENTREVISTA.md` con las palabras que usó. Así la
charla se puede cortar y seguir otro día. Si todavía no hay nombre, usar uno provisorio y decirlo una vez.

**Cada cuatro o cinco respuestas,** el mensaje empieza contando el juego en tres líneas, para que corrija.

### Qué hay que saber al final
En este orden, salteando lo que ya contó. Son temas, no preguntas para leer en voz alta.

1. Qué tiene que sentir el que juega, y qué juegos, películas o dibujos lo inspiran.
2. Qué hace el jugador minuto a minuto, y qué decisión difícil toma a cada rato.
3. Qué se le opone, y cómo se entera de que está en peligro.
4. Cómo se gana, cómo se pierde, cuánto dura una partida y qué pasa después de perder.
5. Desde dónde se ve y con qué se maneja.
6. El mundo y el tema.
7. La historia, los personajes y cómo hablan, si los hay.
8. El estilo de arte: colores, tamaño, luz, referencias.
9. El sonido: qué se tiene que oír sí o sí.
10. Qué no puede faltar, y qué no quiere que sea.

Suele llevar entre diez y quince preguntas. Si dice "listo" antes, proponer lo que falta todo junto, como decisiones
de Claude, para que lo corrija de una vez.

## El recorte
Es la última pregunta, y va siempre. Repartir todo lo hablado en tres listas y preguntar qué cambiaría:

- **Primera versión:** lo mínimo para saber si se siente lo que tenía que sentirse. Un lugar, formas simples y la
  decisión difícil del punto 2. Se tiene que poder jugar al terminar el primer paso del plan.
- **Juego completo:** lo que hace falta para darlo por terminado.
- **Ideas para después:** todo lo demás. No se hace hasta terminar.

## Los documentos
Se escriben en `prototypes/<nombre>/` cuando el recorte está aprobado. Cada dato va en uno solo.

| Archivo | Qué tiene |
|---|---|
| `DISENO.md` | La idea en una frase; qué se tiene que sentir; la partida paso a paso; cómo se gana y se pierde; controles; reglas de cada cosa con sus números iniciales; las tres listas del recorte; **lo que decidió Claude**, con su motivo; qué mirar al jugarlo para saber si funciona |
| `ARTE.md` | Tema, estilo, referencias, paleta con sus colores, luz, y las listas de imágenes (con tamaño y variantes) y de sonidos (cuándo suena cada uno) |
| `GUION.md` | Historia, personajes, todos los textos del juego y el final. Sólo si hay historia o diálogos |
| `PLAN.md` | Versión de Palamedes; qué falta en el motor y dónde se resuelve; los pasos. Cada paso termina en algo que se juega, y dice cómo comprobarlo. **El paso 1 es la primera versión del recorte**, con formas simples y sin historia |

- Los números son un punto de partida: van en las perillas y se ajustan jugando.
- Los textos y nombres inventados por Claude se marcan como propuesta.
- Nunca afirmar que algo es divertido: eso se juzga jugando.

## Cerrar
1. Releer `ENTREVISTA.md` contra los documentos. Todo lo que se dijo tiene que estar en alguno, sin cambiarle el
   sentido.
2. Mandar un mensaje corto: qué es la primera versión, lo que decidió Claude y dónde están los archivos. Terminar
   preguntando si los aprueba.
3. Con la aprobación, el juego lo hace un agente nuevo, abierto en esa carpeta. Este skill termina ahí.
