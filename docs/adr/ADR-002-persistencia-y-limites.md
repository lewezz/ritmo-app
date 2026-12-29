# ADR-002 — Persistencia, límites y deshacer

Fecha: 2026-12-28 · Estado: aceptada

**Decisión.** `rusqlite` 0.44.0 con SQLite incluido. Dependencias:
`macos -> storage -> app -> core`. Un hilo dueño de la conexión recibe comandos y
responde tras el commit con el estado completo.

- **Migraciones** numeradas, en una transacción, con `user_version` y
  `application_id`. Un archivo ajeno, dañado o más nuevo se rechaza sin modificarlo.
- WAL, `synchronous=FULL`, claves foráneas y espera de 5 s. Carpeta con permisos 0700.
- **Revisión por registro**: una escritura sobre una versión antigua falla con
  `Conflict` en lugar de sobrescribir.
- **Deshacer** vive en memoria y dura una sesión. Restaura el registro con su revisión
  anterior, así que se pueden deshacer varias acciones seguidas. Si algo cambió
  después, se rechaza.
- Deshacer una captura o una tarea nueva la **archiva**. Deshacer una conversión
  **elimina la tarea derivada**, solo si no se ha editado: el texto original queda en
  la bandeja, pero se pierde lo añadido en el formulario de conversión.
- La bandeja usa `task_id` con clave foránea en lugar de `target_type/target_id`.
  Citas y notas tendrán su propia columna.
- El borrador de captura se guarda al salir del campo, de la app o al cambiar de app.
- No se usa `serde` todavía; entrará con la exportación (M5).
