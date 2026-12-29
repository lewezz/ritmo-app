# Estado de Ritmo

Actualizado: 2026-12-28

| Fase | Estado |
|---|---|
| M0 — prueba técnica | Implementada. **Falta la comprobación manual** de VoiceOver y foco |
| M1 — flujo vertical | Implementada; criterios verificados con pruebas automáticas |
| M2 — planificador y Hoy | Implementada; criterios verificados con pruebas automáticas |
| M3 — agenda y 0.1 | **Siguiente.** Sin empezar |

No es todavía la 0.1: falta la agenda y nadie ha usado la app a mano.

## Entorno

macOS 27.2.1 (26B131), arm64, Command Line Tools con SDK 27.2, sin usar Xcode.
Rust no estaba instalado: se instaló rustc/cargo 1.101.0 con rustup, perfil mínimo,
sin modificar `.zshrc`. MSRV declarada 1.89 (la exigen `rusqlite` y `uuid`), no probada.

## Verificado

`scripts/check.sh` completo, sin fallos: formato, 65 pruebas, clippy con
`-D warnings`, bundle release firmado ad hoc y smoke.

- **Dominio (24):** reglas, cambios de hora, fin de año, ranking, empates, capacidad
  cero, día mínimo, selección manual, zonas y el ejemplo de 60 min (A/B/D).
- **Presentación y formularios (16).**
- **SQLite temporal (25):** migración desde el primer esquema, reapertura, atomicidad con
  fallo simulado, deshacer, conflictos, archivo dañado, plan tras reinicio, regreso.
- **Smoke:** ventana real con eventos de teclado y menús, desde un `.app`: captura con
  tildes, conversión, deshacer, plan, «Me cuesta empezar», completar, reabrir,
  `kill -9` y persistencia, borrador, guardado que falla, modo oscuro y salida normal.
- `dist/Ritmo.app` abierto con `open` y perfil temporal: arranca, crea la base de datos y
  no abre conexiones de red.

## Sin verificar (requiere una persona)

La sesión no tenía permiso para capturar la pantalla ni controlar otras apps. El smoke
actúa dentro del proceso y no sustituye esto:

- [ ] VoiceOver: campo de captura, listas, tarjeta de Hoy y formularios.
- [ ] Recorrido solo con teclado, orden del tabulador y foco visible.
- [ ] Aspecto en pantalla. En las imágenes del smoke la selección de la barra lateral sale
      negra; parece un efecto de dibujarla fuera de pantalla.
- [ ] Teclas muertas (´ + a), ratón, doble clic y que los encabezados no se seleccionen.
- [ ] Ventana pequeña, pantalla completa y texto largo.
- [ ] Aviso al no poder abrir los datos (Reintentar / Salir) y al no poder guardar el
      borrador al salir.
- [ ] macOS 14: es el mínimo declarado, pero solo se ha ejecutado en 27.2.

## Limitaciones conocidas

- «Aplazar» rápido es solo a mañana; otra fecha, desde Editar.
- El plan de un día nuevo aparece al volver a la app o tras cualquier acción, no justo a
  medianoche si la ventana sigue activa.
- El botón «Empezar» de la tarjeta llegará con el modo concentración (M4).
- Los mensajes de estado no se anuncian a VoiceOver.

## Siguiente: M3

1. Citas: dominio con zona e intervalo, migración 0003, CRUD y conversión de bandeja.
2. Agenda por día y semana, sin cuadrícula mensual.
3. Ventanas e intervalos ocupados en `propose`: solapes, medianoche, cambios de hora,
   tramos fragmentados.
4. Plazos con hora.
5. Recorrido de un día completo sin conexión.
