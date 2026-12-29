# Ritmo

Organizador personal para macOS: captura rápida, bandeja, tareas y un plan diario
realista. Rust + AppKit nativo, datos en SQLite local, sin red ni cuentas.

Estado y pruebas: [docs/ESTADO.md](docs/ESTADO.md). Especificación:
[docs/PLAN_DESARROLLO.md](docs/PLAN_DESARROLLO.md). Decisiones: [docs/adr](docs/adr).

## Requisitos

- macOS 14 o posterior en Apple Silicon (probado solo en macOS 27.2).
- Herramientas de línea de comandos de Xcode (`xcode-select --install`).
- Rust estable 1.89 o posterior ([rustup.rs](https://rustup.rs)). Si `cargo` no
  aparece en el terminal: `. "$HOME/.cargo/env"`.

## Uso

```sh
scripts/build-app.sh            # genera dist/Ritmo.app (firma ad hoc, uso local)
open dist/Ritmo.app

# Con datos de prueba, sin tocar los reales:
open -n dist/Ritmo.app --args --data-dir /tmp/ritmo-demo
cargo run -p ritmo-macos -- --data-dir /tmp/ritmo-demo
```

Los datos reales están en `~/Library/Application Support/Ritmo/ritmo.sqlite3`.
No están cifrados por Ritmo.

**Copia de seguridad manual** (consistente aunque la app esté abierta; no copies
solo el archivo principal):

```sh
sqlite3 ~/Library/Application\ Support/Ritmo/ritmo.sqlite3 ".backup '$HOME/Desktop/ritmo-copia.sqlite3'"
```

### Atajos

| Atajo | Acción | Atajo | Acción |
|---|---|---|---|
| ⌘N | Capturar | ⌘1 / ⌘2 / ⌘3 | Hoy / Bandeja / Tareas |
| Intro / Esc | Guardar / salir del campo | ⇧⌘N | Nueva tarea |
| ⌘T | Convertir en tarea | ⌘E | Editar |
| ⌘D / ⌘R | Hecho / Reabrir | ⌃⌘P | Aplazar a mañana |
| ⌃⌘T / ⌃⌘D | Añadir a hoy / quitar de hoy | ⌥⌘↑ | Subir prioridad |
| ⌘J | Me cuesta empezar | ⌘K | Ajustar mi plan |
| ⌃⌘A / ⌃⌘R | Archivar / Recuperar | ⌘Z | Deshacer |

## Desarrollo

```sh
scripts/check.sh   # todo lo siguiente, en paralelo
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
scripts/smoke.sh   # maneja la ventana real con un perfil temporal; necesita sesión gráfica
```

| Crate | Contenido |
|---|---|
| `crates/ritmo-core` | Entidades, reglas y planificador puro |
| `crates/ritmo-app` | Casos de uso, puertos, deshacer y worker de almacenamiento |
| `crates/ritmo-storage` | SQLite y migraciones (`migrations/`, solo se añaden) |
| `apps/macos` | AppKit. `presenter.rs` decide qué se muestra y no usa AppKit |

En un sistema que no sea macOS se pueden probar las tres primeras con
`cargo test -p ritmo-core -p ritmo-app -p ritmo-storage`.
# ritmo-app
