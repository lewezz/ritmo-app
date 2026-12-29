# Evidencia científica y traducción al diseño

Revisión narrativa inicial, no sistemática, actualizada para este plan el 28 de diciembre de 2026. Las fuentes respaldan mecanismos o intervenciones estudiadas, no la eficacia de Ritmo. La aplicación no elimina por completo la motivación ni sustituye atención profesional. No utilizar lenguaje terapéutico o diagnósticos en la UI.

| Evidencia | Traducción a Ritmo | Límite |
|---|---|---|
| Intenciones de implementación (Gollwitzer y Sheeran, 2006) | Rutina si-entonces: señal concreta, acción y hora opcional. | Los efectos sobre objetivos no demuestran que un usuario sin intención inicial vaya a actuar. |
| Externalización de intenciones (Gilbert et al., 2023) | Captura rápida, bandeja fiable y recordatorios específicos. | Recordar una acción no garantiza realizarla; no bombardear con notificaciones. |
| Formación de hábitos (Lally et al., 2010) | Repetición ligada a contexto, recuperación sin penalización. | Estudio de comportamientos cotidianos específicos; plazos de automaticidad muy variables. No prometer hábito en 21 o 66 días. |
| Seguimiento de objetivos (Harkin et al., 2016) | Registro de avance y revisión semanal breve y opcional. | No demuestra superioridad de rachas, puntuaciones o gráficos concretos. |
| COM-B (Michie et al., 2011) | Respuestas diferentes ante falta de capacidad, oportunidad o impulso. | Marco para diseñar intervenciones, no validación de un algoritmo ni diagnóstico individual. |
| Intervenciones contra procrastinación (van Eerde y Klingsieck, 2018) | Definir un paso alcanzable, planificación y respuesta al bloqueo. | Las intervenciones estudiadas tienen varios componentes; no atribuir efecto aislado a dividir tareas. |

## Referencias verificadas

1. Gollwitzer, P. M., & Sheeran, P. (2006). Implementation Intentions and Goal Achievement: A Meta-analysis of Effects and Processes. 94 pruebas independientes; efecto medio-grande en consecución de objetivos (d = 0,65). https://doi.org/10.1016/S0065-2601(06)38002-1
2. Gilbert et al. (2023). Outsourcing Memory to External Tools: A Review of ‘Intention Offloading’. Revisión de estrategias de apoyo externo a la memoria prospectiva. https://doi.org/10.3758/s13423-022-02139-4
3. Lally, P., van Jaarsveld, C. H. M., Potts, H. W. W., & Wardle, J. (2010). How are habits formed: Modelling habit formation in the real world. https://doi.org/10.1002/ejsp.674
4. Harkin, B., et al. (2016). Does monitoring goal progress promote goal attainment? A meta-analysis of the experimental evidence. https://doi.org/10.1037/bul0000025
5. Michie, S., van Stralen, M. M., & West, R. (2011). The behaviour change wheel: a new method for characterising and designing behaviour change interventions. https://doi.org/10.1186/1748-5908-6-42
6. van Eerde, W., & Klingsieck, K. B. (2018). Overcoming procrastination? A meta-analysis of intervention studies. https://doi.org/10.1016/j.edurev.2018.09.002

## Hipótesis propias que hay que evaluar

- Máximo de tres prioridades (una en día mínimo), reserva del 20%, estimación provisional de 15 minutos, ranking por plazos/importancia y revisión de retorno a los tres días.
- Una única siguiente acción visible, captura en menos de cinco segundos, intervención de bloqueo con elección corta, ausencia de rachas punitivas, plan diario opcional.
- Cualquier duración propuesta de sesión o revisión. No existe aquí una prescripción científica para estos valores.

Mantener esta separación en nuevos ADR, documentación y textos de interfaz. Si se cambia un parámetro, registrar la hipótesis, razón, resultados observados y limitaciones. No presentar el diseño como científicamente validado hasta una evaluación adecuada.

## Documentación técnica de partida

- objc2 (ejemplo de aplicación AppKit): https://docs.rs/objc2/latest/objc2/
- objc2-app-kit (ciclo de vida y bindings): https://docs.rs/objc2-app-kit/latest/objc2_app_kit/
- Apple AppKit / NSWindow: https://developer.apple.com/documentation/appkit/nswindow
- rusqlite: https://github.com/rusqlite/rusqlite
- Claude Code: https://code.claude.com/docs/en/quickstart

Consultar documentación de las versiones realmente instaladas durante M0; estos enlaces no fijan una versión ni certifican compatibilidad entre dependencias.
