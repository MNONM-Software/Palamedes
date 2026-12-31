# Base de seguridad

Búsqueda del 29/12/2026 en la base de RustSec, sobre las versiones fijadas en `Cargo.lock`.

| Dependencia | Resultado |
|---|---|
| `wgpu` 30.0.2, `winit` 0.30.13, `png`, `pollster`, `wasm-bindgen-futures` | Sin avisos |
| `egui` 0.38.1, `glam` 0.34.4, `kira` 0.12.6, `web-time` 1.1.0 | Sin avisos |
| `gltf` 1.4.1, `gltf-json` (31/12/2026, base OSV) | Sin avisos |
| `serde_json` | RUSTSEC-2026-0649, 0650 y 0659: se fijó 1.0.157, que los corrige |
| `rmcp` 3.17.1 (30/12/2026) | Trae `chrono`, con RUSTSEC-2026-0543: se usa sin esa feature |
| `ewebsock` 0.8.0, `tokio` 1.55.1, `axum` 0.8.9 (30/12/2026) | Sin avisos |

Las dependencias indirectas las revisa `cargo audit` en `security.yml`, en cada PR, en cada push a
`main` y una vez por semana.

## Avisos aceptados
- **RUSTSEC-2026-0192**, `ttf-parser` 0.25.1 sin mantenimiento. No es una vulnerabilidad y no hay
  reemplazo directo: llega por `winit`. `cargo audit` lo informa sin fallar. Revisarlo al actualizar
  `winit`.
