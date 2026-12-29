# Ritmo — instrucciones del proyecto para Claude Code

Nombre provisional. Aplicación personal de organización para macOS, escrita en Rust, con interfaz AppKit nativa y funcionamiento local. El objetivo es que organizarse requiera menos esfuerzo, decisiones y motivación sostenida; no crear un gestor de tareas más. Inglés primero (decisión del usuario, 2026-12-29): interfaz, código, identificadores y documentación nueva en inglés; otros idiomas, más adelante.

## Documentos y orden de trabajo

- Lee `docs/PLAN_DESARROLLO.md` antes de implementar o cambiar arquitectura. Contiene alcance, UX, modelo, algoritmo, criterios de aceptación y fases.
- Lee `docs/EVIDENCIA.md` antes de añadir intervenciones conductuales o afirmaciones científicas.
- Crea `docs/ESTADO.md` y actualízalo al terminar cada incremento: fase, archivos, decisiones, comandos y resultados reales, pruebas pendientes y siguiente tarea. No declares una fase terminada si faltan sus pruebas de aceptación.
- Inspecciona primero el repositorio y las herramientas disponibles. Si ya hay código, conserva los cambios del usuario. No inicialices un workspace encima de código existente sin examinarlo.
- Empieza por M0 y M1 del plan; implementa un flujo vertical real de captura, persistencia y conversión a tarea. No te quedes solo en documentos ni generes todos los módulos de golpe. Continúa por orden únicamente cuando el incremento anterior sea verificable.

## Restricciones no negociables

- Solo macOS en esta etapa. Rust estable + AppKit mediante `objc2`, `objc2-foundation`, `objc2-app-kit`. Sin Tauri, WebView, Electron, HTML, JavaScript o Swift como capa de UI. Un cambio de stack necesita decisión explícita del usuario.
- Dominio, planificación y casos de uso en Rust independiente de Apple, SQLite y UI. Preparar la futura web con límites claros, no implementarla ahora.
- SQLite local, sin cuenta, servidor, API externa, LLM, telemetría ni acceso a red en tiempo de ejecución. No pedir permisos innecesarios. No sincronizar por carpetas cloud.
- Cada dato introducido debe persistir; nunca simular guardado, notificaciones o tests. No modificar datos reales en tests. No borrar datos automáticamente ni ejecutar comandos destructivos o publicar código sin autorización.
- Priorizar usabilidad: captura de un campo, máximo tres prioridades voluntarias, una acción siguiente visible, recuperación sin penalización, aplazamiento explícito, edición y deshacer. No forzar tutoriales, rachas, puntos ni formularios diarios.
- El planificador sugiere, explica y permite modificar. No oculta obligaciones vencidas ni mueve citas o plazos sin consentimiento. No diagnosticar ni prometer resultados clínicos.

## Ingeniería y verificación

- Cargo workspace mínimo; dependencias estables verificadas en sus fuentes oficiales; `Cargo.lock` en control de versiones. Registrar decisiones y versiones reales, no inventar APIs.
- AppKit en el hilo principal, con `MainThreadMarker` según corresponda. Aislar FFI/`unsafe` en el adaptador macOS; comentar precondiciones de seguridad. Mantener vivos delegates/targets. Evitar E/S lenta en el hilo UI; devolver resultados al main thread. No permitir unwinding cruzando FFI.
- Usar tipos de dominio, errores tipados, transacciones, migraciones y un reloj inyectable. No usar `unwrap`/`expect` para fallos recuperables en producción. `core` no usa `unsafe`.
- Ejecutar `cargo fmt --all -- --check`, `cargo test --workspace --locked` y `cargo clippy --workspace --all-targets --locked -- -D warnings` en macOS después de generar el lockfile. Añadir comprobaciones de compilación release y bundle según la fase.
- En host no macOS, prueba las crates portables y registra el bloqueo de AppKit. No uses stubs como sustituto de la verificación real. La GUI y el bundle deben verificarse en un Mac.
- Al entregar cada incremento: resumir lo construido, evidencias de tests, limitaciones, instrucciones para probar y siguiente paso. No declarar pruebas manuales que nadie haya realizado.
