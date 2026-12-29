# ADR-001 — Interfaz AppKit desde Rust con objc2

Fecha: 2026-12-28 · Estado: aceptada

**Decisión.** `objc2` 0.6.5, `objc2-foundation` y `objc2-app-kit` 0.3.2, `block2` 0.6.2
y `dispatch2` 0.3.1. Controles nativos con Auto Layout, sin nibs ni Xcode. API
comprobada en las fuentes de esas versiones y en el ejemplo oficial de `objc2`.

**Consecuencias y reglas.**

- `objc2-app-kit` va sin sus features por defecto: enlazaban CloudKit, Core Data y
  otros frameworks sin uso. Al usar una clase nueva hay que añadir su feature.
- Un único `Controller` (delegate) vive todo el proceso; por eso es un target débil
  válido para todos los controles.
- AppKit puede llamar de vuelta de forma síncrona: ningún préstamo de `RefCell` se
  mantiene mientras se le llama.
- `panic = "abort"`: un pánico no puede atravesar marcos de AppKit. Lo confirmado
  al usuario ya está en disco.
- Los eventos del worker llegan por la cola principal. Esa cola no se vacía mientras
  ejecuta un bloque: no se debe llamar a `terminate:` desde un bloque si hay que
  esperar el guardado.
- Objetivo macOS 14 (`.cargo/config.toml`), solo arm64. Intel sin probar.
