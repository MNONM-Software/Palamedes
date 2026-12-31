# my-game

Un juego hecho con Palamedes.

- **Cómo se usa el motor:** `docs/PALAMEDES.md`. Leerlo antes de escribir código.
- **Qué juego es:** `DISENO.md`, si existe, manda sobre el código. Si hay `PLAN.md`, dice en qué orden se hace. Lo que
  no esté decidido y cambie el rumbo se pregunta; el resto se decide, se dice y se anota.
- **Lo que viene hecho** (alguien que camina y junta monedas) es un ejemplo para reemplazar.

## Dónde va cada cosa
- `sim`: las reglas. Del motor sólo usa `palamedes-core`. No sabe de pantallas, teclas, sonidos, archivos ni relojes.
- `app`: une las reglas con el motor: teclas, dibujo y sonidos.
- `assets/data/tuning.json`: los números que se ajustan jugando. Los que estén en `pinned.json` no se tocan sin permiso.
- `assets/CREDITOS.md`: de dónde sale cada imagen y cada sonido.

## Reglas
- Todo lo que afecta el resultado vive en el estado de `sim`. El azar sale de `Random`, guardado ahí.
- Algo jugable cuanto antes, con formas simples. El arte, después.
- Nunca afirmar que algo es divertido: eso lo juzga quien juega.
- El juego no depende de `wgpu`, `winit`, `kira` ni `egui`. `unsafe` prohibido.
- Si falta algo en el motor, resolverlo en el juego y anotarlo. El motor no se cambia sin preguntar.
- Código y commits en inglés.

## Ver
```bash
cargo run -p my-game --features dev                          # jugar, con las herramientas
cargo run -p my-game -- --capture 600 out.png                # el tick 600 sin ventana
cargo run -p my-game -- --replay marks/001/recording.json    # repetir una marca
trunk serve                                                  # en el navegador
palamedes publish                                            # en `publish/`, listo para pasárselo a alguien
```

## Verificación
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p my-game --target wasm32-unknown-unknown
```
Si el cambio se ve, revisar además una captura.
