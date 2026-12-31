# Palamedes

Motor de videojuegos propio en Rust, para PC y web.

## Qué leer
1. `GENESIS.md`: decisiones, reparto de trabajo e hitos. Es la fuente de verdad.
2. `docs/ARQUITECTURA.md`: cómo se comporta el motor por dentro, y qué está decidido o abierto.

## Cómo se trabaja
- MNONM define la arquitectura y Claude escribe todo el código. Antes de implementar una parte, explicar
  cómo funcionaría por dentro, con opciones, costos y una recomendación. Decide MNONM.
- Al terminar, mostrar cómo quedó.
- Es obligatorio respetar la arquitectura. Si un cambio no se puede hacer respetándola, no la rompas ni
  busques un atajo: frená, explicá qué regla choca y por qué, y consultá.
- Los cambios de arquitectura se anotan en `DECISIONES.md`.

## Reglas
- Código, commits y nombres en inglés. La documentación puede ir en castellano.
- El motor nunca conoce a un juego. Los juegos no ven tipos de `wgpu`, `winit`, `kira` ni `egui`.
- `palamedes-core` y `palamedes-render` no dependen de los otros crates del motor.
- Lo nuevo entra como módulo. Un crate nuevo necesita una frontera que lo justifique.
- Las versiones se fijan en el `Cargo.toml` raíz. Consultar antes de agregar un crate.
- Leer la documentación de la versión fijada, no escribir APIs de memoria.
- Nada entra al motor si un juego no lo necesita. `unsafe` prohibido. Sin `unwrap()` fuera de tests.
- Los errores dicen cómo arreglarse.
- Commits sin `Co-Authored-By: Claude` ni otra atribución a Claude.
- Secretos sólo en variables de entorno.

## Verificación
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p examples --target wasm32-unknown-unknown
tools/check_web.sh                                         # necesita Chrome; si no está, lo corre el CI
```
Si el cambio es visual, verlo además en PC y en el navegador, y revisar una captura.
