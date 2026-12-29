# Empezar con Claude Code en tu Mac

Este paquete contiene la especificación, no el código de la aplicación.

1. Descomprime `ritmo-claude.zip`. Usa la carpeta `ritmo-claude` como raíz del futuro repositorio (o copia `CLAUDE.md` y `docs/` a un repositorio vacío).
2. Comprueba que tienes Rust/Cargo, las herramientas de línea de comandos de Xcode y Claude Code. Si falta algo, instala desde las fuentes oficiales; no es necesario instalar componentes del stack web.
3. Abre Terminal y entra en esa carpeta (puedes escribir `cd ` y arrastrarla al Terminal). Ejecuta `claude`.
4. Pega el siguiente mensaje en Claude Code. Autoriza solo las operaciones necesarias para el repositorio; no desactives sus permisos.

## Mensaje inicial para Claude Code

Lee CLAUDE.md, docs/PLAN_DESARROLLO.md y docs/EVIDENCIA.md por completo. Actúa como ingeniero principal de Rust y diseñador de producto macOS. Revisa el entorno y el repositorio, identifica riesgos y registra decisiones técnicas. Empieza a implementar M0 y después M1 si M0 supera sus criterios. Quiero una aplicación AppKit nativa escrita en Rust, no una WebView ni una demo sin persistencia. Crea el workspace, la ventana funcional, SQLite con migraciones y el primer flujo vertical: captura rápida → bandeja → tarea → completar → persistencia al reiniciar. Ejecuta las pruebas y genera el bundle local cuando el entorno lo permita. No empieces la web ni añadas IA o servidor. Si faltan herramientas, no inventes resultados ni cambies el stack: registra el bloqueo y completa lo que pueda verificarse. Actualiza docs/ESTADO.md y el README técnico con comandos reales, pruebas ejecutadas y siguiente fase. Toma decisiones pequeñas y reversibles sin pedirme confirmación, respetando los permisos y las restricciones del proyecto.

## Mensaje para continuar en otra sesión

Lee CLAUDE.md, docs/ESTADO.md y el plan. Revisa el estado real del repositorio y verifica los criterios pendientes. Continúa por el siguiente incremento incompleto. Implementa código funcional, ejecuta las pruebas, actualiza el estado y comunica bloqueos sin afirmar verificaciones que no has hecho.

## Decisiones iniciales revisables

Nombre Ritmo, macOS 14+, Apple Silicon como objetivo inicial, AppKit mediante objc2, SQLite local y parámetros experimentales del planificador. Confirmar compatibilidad en el Mac del usuario. No hay aplicación compilada todavía ni validación clínica de la metodología.
