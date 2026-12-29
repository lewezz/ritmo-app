# Ritmo — especificación de producto y plan de desarrollo

Versión del plan: 0.1 · 28 de diciembre de 2026

## 1. Producto

Una aplicación de organización personal para personas a las que les cuesta mantener un sistema organizativo. Debe transformar entradas desordenadas en acciones claras, ofrecer un plan diario realista y permitir volver a empezar después de una interrupción. No requiere diagnóstico ni está destinada a tratar un trastorno. No presupone falta de voluntad: la capacidad, el tiempo, el contexto y el descanso también importan.

**Hipótesis de producto:** si capturar cuesta poco, los siguientes pasos son concretos, las obligaciones se recuerdan en el contexto adecuado y se facilita la recuperación, el usuario necesitará menos esfuerzo consciente para mantener su organización. Es una hipótesis por evaluar, no un resultado probado de Ritmo.

Usuario inicial: una sola persona, en su Mac, para asuntos personales y profesionales. Sin colaboración. El nombre es provisional, sin comprobación de marca. El producto puede cambiar de nombre sin migrar los identificadores técnicos.

### Alcance de 0.1 y 1.0

- 0.1 (M0–M3): captura, bandeja, tareas, pantalla Hoy, planificador determinista, agenda interna básica, persistencia local y un flujo de recuperación. Debe poder utilizarse para un día de trabajo real.
- 0.2 (M4): notas, proyectos sencillos, rutinas si-entonces, recordatorios locales, concentración y revisión semanal breve.
- 1.0 (M5–M6): búsqueda, exportación/restauración, accesibilidad, empaquetado y corrección de fallos detectados en el piloto. Sincronización y web quedan fuera incluso de 1.0.
- No desarrollar en esta etapa: IA generativa, cuentas, autenticación, colaboración, servidor, web/PWA, móvil, integraciones externas, finanzas, adjuntos, edición enriquecida, gestión de recursos o recurrencias complejas. Calendario de Apple/EventKit es una ampliación posterior; la agenda inicial es propia.

## 2. Método de organización incorporado

El ciclo principal es **capturar → aclarar → elegir → actuar → revisar/retomar**. No exige conocer GTD, COM-B o ninguna metodología.

1. Capturar: un texto libre, con Enter para guardar; ningún otro dato obligatorio. Todo llega a una bandeja persistente.
2. Aclarar: una entrada puede convertirse en tarea, cita o nota, o archivarse. Preguntar solo lo necesario según el tipo. Para una tarea ambigua, sugerir redactar el próximo paso con un verbo y un objeto; ofrecer un ejemplo, no inventar acciones específicas.
3. Elegir: sugerir hasta tres prioridades según obligaciones, tiempo disponible y duración estimada. Mantener una sección separada de vencimientos e incompatibilidades; nunca esconderlas por el límite de tres.
4. Actuar: mostrar una sola siguiente acción, con Empezar, Hecho, Aplazar y Me cuesta empezar. No imponer un temporizador. Permitir definir el primer paso y una sesión opcional.
5. Revisar/retomar: cerrar el día de manera opcional; al regresar, ofrecer un repaso corto y un nuevo plan sin acumular automáticamente todos los pendientes en Hoy.

### Fricciones y respuesta del sistema

| Situación | Respuesta de Ritmo |
|---|---|
| Olvido algo | Captura rápida y recordatorio específico opcional. |
| No sé qué hacer | Mostrar una acción recomendada con explicación. |
| No sé cómo empezar | Pedir un paso mínimo, editable. |
| No tengo tiempo | Proponer un plan más corto y avisar de conflictos. |
| Me faltan recursos | Marcar la tarea como en espera y registrar qué falta. |
| Me distraigo | Modo concentración voluntario, sin bloquear otras apps. |
| No he usado la app durante varios días | Ofrecer retomar desde hoy, sin reproches ni mover fechas. |
| Quiero crear una rutina | Vincular una señal existente a una acción concreta y alternativa mínima. |

Estas intervenciones están inspiradas en evidencia (ver EVIDENCIA.md). Los límites de tres tareas, duración de sesiones, reserva de tiempo y diseño de recuperación son decisiones experimentales.

## 3. Experiencia de usuario

### Navegación

Una ventana principal AppKit, barra lateral (Hoy, Bandeja, Tareas, Agenda; añadir Proyectos, Notas y Rutinas cuando sean funcionales), panel central y detalles bajo demanda. Captura rápida siempre visible. La navegación no debe mostrar botones sin implementar. Revisión semanal accesible desde Hoy o menú. Preferencias en menú nativo.

Boceto conceptual de Hoy:

```text
┌──────────────┬─────────────────────────────────────────────────────┐
│ Ritmo        │ Hoy                                      + Capturar │
│              │                                                     │
│ Hoy          │ Próxima acción                                      │
│ Bandeja   2  │ Abrir la factura de electricidad                   │
│ Tareas       │ 10 min · vence mañana                               │
│ Agenda       │ [Empezar] [Hecho] [Me cuesta empezar]                │
│              │                                                     │
│              │ Tus prioridades (2 de 3)                           │
│              │ □ Pagar factura       □ Preparar documentación       │
│              │                                                     │
│              │ Agenda                 Requiere atención            │
│              │ 10:00–11:00 Reunión    1 obligación vencida         │
│              │ [Ajustar mi plan]                                   │
└──────────────┴─────────────────────────────────────────────────────┘
```

No es una cuadrícula rígida: usar Auto Layout y comportamiento de redimensionado. Usar tipografía y colores semánticos del sistema, modo claro/oscuro automático, foco visible, contraste, selección de texto, VoiceOver y navegación por teclado. No basar el estado solo en colores. Idioma inglés por ahora (decisión del 29 de diciembre de 2026; los textos de ejemplo de este plan son orientativos); cadenas visibles centralizadas, listas para traducción; más idiomas después. Fechas de presentación según locale del sistema.

### Flujos de aceptación UX

- Primera apertura: entrar directamente en Hoy vacío, con invitación a capturar y sin pedir registro ni configurar objetivos. Datos de ejemplo solo en modo demo o fixture separado.
- Captura: `⌘N` abre/activa captura desde la app; Enter guarda y permite capturar otra entrada; Escape cierra sin perder borrador no enviado de forma silenciosa. Atajo global fuera de la app queda opcional después de M5.
- Bandeja: convertir una entrada en una tarea con título, duración opcional y fecha si procede; preservar el texto original. Deshacer revierte la conversión de forma consistente. Citas piden inicio y fin; notas piden únicamente contenido. Ninguna entrada desaparece al cerrar la app.
- Tareas: crear, editar, completar, reabrir, archivar, aplazar, buscar (M5). Fechas límite y fechas planificadas son distintas. Proyecto y siguiente paso opcionales.
- Agenda: lista de hoy/semana, editor de cita, navegación por fecha, bloques fijos y planificados distinguidos. No empezar por un calendario mensual con arrastrar y soltar.
- Hoy: generar sugerencias, aceptarlas o editar selección/orden. Los cambios manuales no se sobrescriben al reabrir. Modo día mínimo: una prioridad opcional, avisos de vencimiento intactos. No pedir nivel de energía salvo que el usuario ajuste el plan.
- Regreso: si el último día de uso significativo (captura, avance, planificación) fue hace al menos tres fechas locales, ofrecer una revisión opcional; no interrumpir una nueva captura. Umbral experimental configurable internamente.
- Rutina: «Si termino de desayunar, entonces reviso Hoy». La señal contextual es texto, no se detecta automáticamente. Una hora opcional puede generar un recordatorio real; registrar Hecho/Omitir sin rachas ni sanciones. Una ocurrencia omitida no crea tareas atrasadas en cascada.
- Concentración: empezar/pausar/finalizar, duración opcional y botón de salida. No marcar completada una tarea solo por transcurrir el tiempo. Al reabrir después de suspensión, mostrar sesión interrumpida/reanudable sin inventar tiempo activo.
- Bloqueo: botón «Me cuesta empezar»: elegir opcionalmente entre No sé cómo, No tengo tiempo, Estoy cansado, Me falta algo, Otro. Mostrar una intervención pertinente. No guardar diagnósticos ni perfil emocional obligatorio.
- Textos de ejemplo: «¿Qué tienes en mente?», «¿Cuál sería el primer paso?», «Estas obligaciones necesitan atención», «Puedes retomar desde hoy». Evitar «Has fallado», «Racha perdida», «Vas por detrás».

## 4. Arquitectura técnica

### Decisión propuesta: AppKit directamente desde Rust

Usar `objc2`, `objc2-foundation` y `objc2-app-kit` para una interfaz con controles reales de macOS. El código de la app y del dominio estará en Rust. Esta vía es más trabajosa que una UI web o dibujada por un motor, pero encaja con la decisión de hacer Mac primero. Validar viabilidad en M0 (lanzamiento, foco, menú, lista, texto en español, VoiceOver básico). No introducir un framework alternativo sin documentar el bloqueo y obtener decisión del usuario.

- Rust estable, edición 2024 si compatible con dependencias verificadas; Cargo workspace. Registrar toolchain exacta y MSRV comprobada.
- Objetivo inicial provisional: macOS 14+, Apple Silicon `aarch64-apple-darwin`. Confirmar la versión real y arquitectura del Mac del usuario mediante comandos no destructivos; soporte Intel en fase de distribución si se puede verificar, no prometer universal sin prueba. Ajustar objetivo documentadamente si el equipo del usuario lo necesita.
- `rusqlite` con SQLite bundled, `serde`/`serde_json`, `uuid` (v4), `chrono`/`chrono-tz` o alternativa equivalente verificada, `thiserror`, `tempfile` para pruebas. No incorporar un runtime asíncrono hasta necesitarlo.
- AppKit: NSApplication, NSWindow, NSViewController, NSSplitViewController o equivalente, NSTableView/NSOutlineView, NSTextField, NSTextView, NSButton, menús nativos. Verificar los nombres de API en la versión instalada de objc2. Usar `MainThreadMarker`, delegates retenidos, Auto Layout y tipos seguros.
- Base local en `~/Library/Application Support/Ritmo/` (resolver mediante APIs del sistema, no concatenar rutas de usuario). Identificador provisional `com.example.ritmo`, estable y reemplazable antes de distribuir. `--data-dir` o mecanismo equivalente para pruebas y demo sin afectar datos reales.
- Persistencia fuera del hilo UI con un worker serial dueño de la conexión; enviar comandos/resultados tipados por canal. En UI, mostrar guardando/error y confirmar solo tras commit. Devolver resultados en hilo principal. No crear un framework reactivo propio.

```text
ritmo/
├── CLAUDE.md
├── Cargo.toml
├── Cargo.lock
├── crates/
│   ├── ritmo-core/       # entidades, reglas, planificador puro
│   ├── ritmo-app/        # casos de uso, puertos, DTOs y reloj
│   └── ritmo-storage/    # implementación SQLite, migraciones
├── apps/
│   └── macos/            # binario, AppKit, adaptadores, recursos
├── scripts/              # build-app.sh, smoke checks
└── docs/                 # plan, evidencia, estado y ADR
```

Dependencias internas: `app -> core`, `storage -> app + core`, `macos -> app + core + storage`. Core no depende de persistencia, red, Apple ni runtime UI. Puertos: `Repository`/unidad de trabajo, `Clock`; cuando se implemente, `ReminderScheduler`. Evitar un repositorio genérico por entidad si complica transacciones. El núcleo devuelve recomendaciones y motivos tipados; la UI los traduce.

## 5. Datos e invariantes

Modelo lógico inicial (tipos de dominio y tablas se refinan mediante migraciones; no crear tablas de funciones aún no implementadas):

| Entidad | Campos esenciales |
|---|---|
| InboxItem | id, raw_text, state (pending/processed/archived), target_type/id opcionales, created_at, updated_at |
| Task | id, title, details, next_action?, state (open/waiting/completed/archived), importance (normal/important), estimate_minutes?, due (opcional), not_before?, project_id?, waiting_reason?, completed_at?, timestamps |
| CalendarEvent | id, title, start/end, timezone, kind (fixed/planned), task_id?, timestamps |
| DailyPlan | id, local_date, timezone, mode (normal/minimal), capacity_minutes, updated_at |
| DailyPlanItem | plan_id, task_id, position, state (selected/done/removed), reason, manual_selection |
| Note | id, title?, body (texto plano/Markdown sin render obligatorio), timestamps |
| Project | id, title, desired_outcome?, state (active/on_hold/completed/archived), timestamps |
| Routine | id, cue_text, action_text, minimum_action?, weekdays, optional_time, timezone, active, timestamps |
| RoutineOccurrence | id, routine_id, local_date, state (done/skipped), recorded_at |
| FocusSession | id, task_id?, start, end?, active_seconds, state |
| Reminder | id, target_type/id, fire_at, state, timestamps |
| Settings | locale, timezone/config, reminder preferences, last_meaningful_use, settings_version |

- UUID estables, timestamps UTC para instantes, fechas de calendario como `LocalDate` + zona IANA explícita. Distinguir plazo de día completo (vence al final de la fecha local) de plazo con hora. Plan diario identificado por fecha/zona; cambios de zona requieren recalcular vista, no alterar instantes guardados. Tratar cambios DST ambiguos/inexistentes con una política explícita y tests; evitar sumar 24 h para días locales.
- Duración positiva y acotada; estimación ausente es distinta de cero. Títulos no vacíos tras trim. Citas con inicio anterior a fin, sin prohibir solapamiento real (mostrar aviso). Una tarea no puede aparecer dos veces en un plan. Finalizar tarea actualiza referencias derivadas o estado del plan atómicamente. Reabrir no la replanifica a escondidas.
- `PRAGMA foreign_keys=ON` por conexión, WAL, busy timeout, migraciones numeradas y transaccionales; verificar esquema y fallar con mensaje recuperable. Conversión de bandeja a destino y deshacer deben ser transacciones. El deshacer de conversión no debe borrar cambios posteriores del destino: comprobar versión/updated_at o pedir revisión.
- Evitar borrado definitivo en flujos normales. Archivo reversible; cualquier purga futura debe ser explícita. No usar triggers de borrado en cascada que eliminen información del usuario inadvertidamente.
- Versionar el formato de exportación JSON; una copia SQLite consistente mediante API de backup (no copiar solo el archivo principal si WAL está activo). Restaurar primero a temporal, validar, hacer copia del estado vigente y reemplazar de forma segura con conexión cerrada; no mezclar sin resolver duplicados. Datos y logs no salen del equipo. No afirmar cifrado de SQLite: permisos locales y FileVault si el usuario lo tiene habilitado; exportaciones son sensibles.

## 6. Planificador determinista v0.1

Función pura que recibe `PlanningInput { now, timezone, work_intervals, capacity_minutes, mode, tasks, events, existing_plan }` y devuelve `PlanningProposal { suggestions, attention, deferred, free_minutes }`. Sin IA. El usuario acepta o cambia el resultado; persistir solo selección confirmada.

1. Obtener intervalos utilizables de hoy a partir de ventanas elegidas y hora actual. Unir intervalos de citas fijas y restarlos una sola vez. Restar además bloques de tareas ya reservados que no formen parte de la nueva propuesta. No asumir que todas las horas del día son laborables. Si no existen ventanas, usar capacidad disponible como presupuesto sin asignar horas concretas; mostrar conflictos conocidos aparte.
2. Presupuesto = mínimo entre capacidad declarada y minutos libres si existen ventanas; reservar por defecto 20% (redondear hacia abajo el presupuesto usable). Valor experimental, editable más adelante. Evitar doble contabilización de citas. Si no hay presupuesto, mostrar atención y opción de cambiarlo, no generar una tarea ficticia.
3. Filtrar tareas abiertas. Excluir archivadas/completadas, en espera o con `not_before` futuro de las propuestas, pero mantener todos los plazos vencidos y conflictos visibles en atención, incluso si la tarea no es elegible. No convertir el aplazamiento en cambio del plazo.
4. Orden lexicográfico estable: plazo vencido, vence hoy, vence en próximas 48 h (o próximas dos fechas locales para plazo de día completo), importancia marcada, resto. Dentro del grupo: plazo más próximo, importancia, antigüedad y UUID. Las categorías y umbrales son heurísticos; añadir explicación basada en la regla que decidió el orden. Tareas sin fecha no aparecen como urgentes.
5. Recorrer en orden y sugerir si duración cabe; usar 15 minutos provisionales si falta estimación y etiquetarlo. Si la primera no cabe, informar del conflicto y ofrecer definir un paso más corto o cambiar capacidad; continuar con las que caben. Si hay ventanas, exigir un tramo continuo suficiente cuando se sugiera bloque horario; no dividir sin permiso. Mostrar las obligaciones que no encajan.
6. Hasta tres prioridades (una en modo mínimo), menos si corresponde. Mantener las selecciones manuales confirmadas; si no caben o hay nuevas urgencias, mostrar conflicto y pedir decisión. No elegir más tareas automáticamente después de completar las actuales; ofrecer recalcular bajo demanda.
7. Devuelve siguiente acción: primera prioridad abierta, con `next_action` si está definida. Si no hay, mostrar título de tarea. No fabricar subtareas. No mover citas ni fechas límite ni modificar tareas desde esta función.

Ejemplo verificable: 60 min disponibles, sin citas, presupuesto 48 min. Tarea A vencida 15 min, B vence hoy 20 min, C importante 30 min, D sin plazo 10 min. Sugerencias A, B y D (45 min), C no encaja en el presupuesto restante. Mostrar motivo y posibilidad de cambiar plan. Si C también vence hoy y no cabe, debe aparecer además como conflicto de atención. Modo mínimo: A únicamente. Presupuesto cero: ninguna sugerencia, A sigue visible como obligación vencida.

## 7. Hoja de ruta ejecutable

### M0 — prueba técnica y arquitectura

- [x] Inspeccionar `uname -m`, `sw_vers`, `xcode-select -p`, `rustc --version`, `cargo --version`, `git status` cuando proceda.
- [x] Verificar documentación oficial de objc2 y ejemplo AppKit; elegir versiones compatibles y registrar ADR-001 (UI), ADR-002 (persistencia y límites), ADR-003 (alcance y fechas).
- [x] Crear workspace mínimo, `.gitignore`, README técnico y estado. Compilar ventana AppKit con campo de texto, botón, menú de aplicación, cierre correcto y layout redimensionable. Sin arquitectura especulativa.
- [ ] Probar captura de texto con tildes, teclas y modo oscuro; comprobar foco/VoiceOver manualmente en Mac. Registrar si falta acceso GUI.
- [x] Añadir script reproducible para generar `.app` con `Contents/MacOS`, `Info.plist` y recursos. No comprar certificado ni notarizar todavía.

Salida: binario funcional y bundle local en Mac; dominio portable compila. Si AppKit no funciona, aislar bloqueo y no cambiar stack sin autorización. Si el host no es Mac, avanzar solo con lo portable y dejar gate de macOS pendiente.

### M1 — primer flujo vertical

- [x] Modelos InboxItem/Task, reloj, errores, puertos, casos de uso capture/list/convert/edit/complete/reopen/archive/undo.
- [x] Migraciones iniciales SQLite y adapter con transacciones; pruebas de archivo temporal y reapertura.
- [x] UI Hoy básica + Bandeja + Tareas; captura rápida, conversión, edición, completar, reabrir y archivar. Hoy puede mostrar una lista simple hasta M2.
- [x] Estados vacío, guardando, error; conservación de borrador ante fallo; atajo `⌘N` y menú Editar funcional para texto.

Aceptación: escribir «Pagar factura», cerrar/reabrir, convertir a tarea, completar y volver a abrir. Persisten datos y estado; deshacer no duplica ni pierde texto. Una escritura que falla no se representa como guardada. Tests y prueba manual documentados.

### M2 — planificador y Hoy

- [x] DailyPlan/DailyPlanItem, fechas, estimaciones, importancia, estados en espera y aplazamiento.
- [x] Implementar el motor anterior con tests de orden, empate, vencidos, capacidad cero, modo mínimo, estimación ausente, selección manual y cambios de fecha/zona.
- [x] UI siguiente acción, prioridades, atención, ajuste de capacidad y explicación. Aceptar/editar/guardar planes; no mover fechas límite.
- [x] Añadir intervención «Me cuesta empezar» (reglas locales + siguiente paso editable) y flujo de retorno tras interrupción.

Aceptación: con el ejemplo de 60 minutos, obtiene A/B/D; conservar plan tras reinicio; todas las vencidas son visibles; el usuario puede sustituir sugerencias y volver después de varios días sin una avalancha automática.

### M3 — agenda y primera versión utilizable 0.1

- [x] CRUD de citas, bloques de tiempo internos y navegación diaria/semanal; conversión de bandeja a cita.
- [x] Integrar intervalos con planificador; test de citas solapadas, medianoche, DST y tarea que no cabe en tramos fragmentados.
- [x] Probar recorrido de un día completo offline. Corregir fallos graves y documentar cómo ejecutar la app y el respaldo manual inicial consistente.

Aceptación: reuniones reducen la capacidad disponible sin contarse dos veces; no se cambia ninguna cita existente al regenerar plan; la app funciona sin Internet. Etiquetar 0.1 solo si M0–M3 verificadas.

### M4 — organización completa 0.2

- [x] Notas, proyectos y vinculación de tareas; conversión de bandeja a nota. Un proyecto puede tener próxima acción, sin generar automáticamente tareas.
- [x] Rutinas si-entonces, registro flexible por fecha local y recordatorios mediante UserNotifications desde un bundle válido. Pedir permiso solo al activar recordatorios; reprogramar/cancelar sin duplicados al editar. Verificar entrega con app cerrada en un Mac real; si permiso denegado, mostrar estado y alternativas. No detectar señales contextuales ficticiamente.
- [ ] Modo concentración, temporizador opcional, pausa/recuperación y revisión semanal corta (pendientes, compromisos próximos, proyectos sin siguiente acción, ajuste de rutinas). No exigir la revisión para seguir usando la app.

Aceptación: una rutina omitida no penaliza ni crea atraso; una nota y proyecto conservan vínculos; recordatorio editado no duplica entrega; la app funciona con notificaciones denegadas; una sesión no completa tareas sola.

### M5 — fiabilidad, privacidad y distribución local

- [ ] Búsqueda en tareas, notas y entradas; archivo recuperable; exportación JSON versionada y backup/restauración comprobados; mensajes de error accionables.
- [ ] Tests de migración, corrupción/error simulado, restauración inválida, caracteres españoles, fecha/zona, listas de 1.000 elementos y tiempo de arranque/captura medidos.
- [ ] Prueba con teclado, VoiceOver, modo oscuro, tamaños de ventana y permisos denegados. Revisar operaciones UI lentas, logs y dependencias/licencias.
- [ ] Release reproducible y bundle `.app`. Firma local ad hoc si procede; firma Developer ID/notarización y distribución pública solo si se solicitan y hay credenciales. No desactivar Gatekeeper. Comprobar soporte real de arquitecturas y sistema mínimo.

### M6 — piloto y 1.0

- [ ] Usar Ritmo con obligaciones reales durante el piloto propuesto. Registrar mejoras y fricciones sin convertir al usuario en operador de estadísticas.
- [ ] Resolver fallos críticos, pérdida de datos, bloqueo, accesibilidad básica y fricción prioritaria. Eliminar módulos/controles que no aporten utilidad.
- [ ] Publicar notas de versión local, límites, manual mínimo y backup probado. Cerrar 1.0 después de verificar los criterios, no solo por terminar el código.

## 8. Estrategia de pruebas y definición de terminado

- Unitarias: reglas de dominio, validación, ranking, presupuestos e intervalos, fechas (Europe/Madrid con cambios DST y fin de año), recuperación, rutinas y clock falso. Pruebas independientes de AppKit.
- Integración: SQLite temporal, migración desde esquema anterior, atomicidad, reapertura, relaciones y deshacer, errores de permisos, exportación/restore round-trip. No probar con el directorio real.
- Smoke en Mac: lanzar `.app`, crear/convertir/completar, matar y reabrir tras guardado, navegar teclado, verificar persistencia. Usar perfil temporal. Si no hay acceso GUI, entregar checklist manual con lo no probado.
- Comandos por incremento: `cargo fmt --all -- --check`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`. En Mac: `cargo build --release --locked -p ritmo-macos` (ajustar al nombre real), script de bundle y comprobación con `open` sobre perfil de prueba. En host no Mac, limitar comandos a paquetes portables.
- Terminado significa código sin placeholders en flujos ofrecidos, pruebas relevantes superadas, migración segura, documentación y estado actualizados, y limitaciones explícitas. Revisar diff y evitar cambios no relacionados.

## 9. Evaluación del producto (no clínica)

Piloto personal: 7 días con sistema habitual y 14 días con Ritmo después de 0.2, ajustable por el usuario. Comparación exploratoria, sin inferir causalidad ni generalizar. Si se prueba con más personas, consentimiento y diseño de evaluación separado.

Métricas voluntarias y locales: tiempo aproximado organizando, obligaciones olvidadas, demora percibida al empezar, aplazamientos repetidos, esfuerzo mental (1–5, encuesta opcional semanal), facilidad para retomar y tareas completadas. No usar el total de tareas como medida única de éxito. En M5, si se registran eventos de uso, que sean agregables, exportables y desactivables; no enviar a servidores ni guardar texto de tareas en eventos de métricas.

Objetivos de UX a comprobar, no resultados garantizados: capturar en menos de 5 s en condiciones normales, generar/ver un plan en menos de 1 min y retomar tras una interrupción sin replanificar manualmente todo. Medir apertura/captura en el Mac real; no inventar cifras.

## 10. Futuro web (solo decisiones de compatibilidad)

Compartir `ritmo-core` y casos de uso en Rust, no AppKit ni necesariamente SQLite. Mantener DTOs serializables, UUID, separación de reloj/almacenamiento, semántica de fechas y formato de exportación versionado. No exponer SQL a UI. Cuando 1.0 esté estable, diseñar servidor y sincronización como proyecto separado (identidad, autorización, conflictos, borrados lógicos, seguridad y privacidad), y elegir interfaz web entonces. No implementar un protocolo de sincronización, CRDT, backend ni WASM ahora. La compatibilidad web no está garantizada hasta probarla; una UI web será una interfaz nueva.
