# ADR-003 — Alcance, fechas y plan diario

Fecha: 2026-12-28 · Estado: aceptada

**Fechas.** Instantes en UTC (microsegundos). Las fechas de calendario llevan zona IANA
(`LocalDay`) y se cuentan por fechas, no por bloques de 24 h. De momento los plazos son
de **día completo**; los plazos con hora quedan para M3, junto a la agenda.

**Tareas.** «En espera» no es un estado: una tarea espera mientras tiene escrito qué le
falta (`waiting_for`). Aplazar fija `not_before` y nunca toca la fecha límite.

**Plan.** Uno por fecha local. Cada elemento es `selected`, `done` o `removed`.

- Nada se guarda hasta que el usuario acepta la propuesta o añade una tarea.
- Lo añadido o movido a mano se conserva al recalcular; lo quitado no se vuelve a
  sugerir ese día. Al terminar no se añade nada solo.
- Completar, aplazar, archivar o dejar en espera actualiza tarea y plan en la misma
  transacción. Reabrir no replanifica; deshacer sí restaura el plan.
- El motivo de cada sugerencia se recalcula, no se guarda.

**Hipótesis de producto, sin respaldo científico específico:** 3 prioridades (1 en día
mínimo), reserva del 20 %, 15 min provisionales, 120 min disponibles el primer día
(después, los del último plan), regreso a partir de 3 fechas sin uso.

**Ambigüedad resuelta.** El plan de desarrollo pide mostrar las vencidas siempre. Si una
vencida ya está entre las prioridades o sugerencias, no se repite en «necesitan atención».
