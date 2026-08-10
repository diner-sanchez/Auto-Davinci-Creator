# Fase 6: arquetipos y secuenciación

## Resultado

La Fase 6 añade un planificador editorial local, determinista y explicable para material hablado en español. Produce y persiste una propuesta de secuencia, pero no escribe clips ni crea timelines en Resolve.

## Límites de arquitectura

```text
React -> Tauri IPC -> analysis_jobs.rs -> archetype-engine
                                      -> analysis-engine
```

- `archetype-engine` es un crate Rust puro, sin React, Tauri, Lua ni API de Resolve.
- React usa exclusivamente comandos Tauri.
- Los planes quedan asociados a `AnalysisJob`; el puente Lua y la timeline no cambian.
- Las señales visuales no se infieren. Los slots de ubicación, público, llegada, desplazamiento y reacciones son opcionales y emiten `visual_signal_pending`.

## Esquemas y persistencia

`ArchetypeDefinition` y `SequencePlan` declaran `schema_version = 1`. Los arquetipos del usuario se guardan como JSON en `<app-data>/analysis/v1/archetypes` mediante reemplazo atómico. Importación, exportación, actualización y eliminación atraviesan la misma validación Rust.

Los ocho integrados son inmutables:

| ID | Nombre | Duración | Formato |
|---|---|---:|---|
| `builtin.invitation` | Invitación o convocatoria | 45 s | 16:9 |
| `builtin.rally` | Lanzamiento regional o mitin | 90 s | 16:9 |
| `builtin.caravan` | Caravana o recorrido | 60 s | 16:9 |
| `builtin.proposal` | Video de propuesta | 60 s | 16:9 |
| `builtin.testimonial` | Testimonio o respaldo | 60 s | 16:9 |
| `builtin.achievement` | Logro o gestión | 60 s | 16:9 |
| `builtin.position` | Posición o respuesta | 60 s | 16:9 |
| `builtin.short_reel` | Reel corto | 30 s | 9:16 |

Todos aceptan 16:9, 9:16 y 1:1 y aplican una tolerancia de duración del 20 %. Para editarlos se crea primero una copia con un ID de usuario estable.

`AnalysisJob.archetype_selection` y `AnalysisJob.sequence_plan` son opcionales con `serde(default)`. Un trabajo anterior que no contenga esas propiedades se abre sin migración destructiva.

## Clasificación y búsqueda

`spanish-rules-v1` normaliza texto y asigna motivos rastreables para doce roles: problema, propuesta, evidencia, compromiso, beneficio, invitación, llamada a la acción, contexto, posición, impacto, hook y cierre. La generación se rechaza con `sequence_language_unsupported` si el idioma detectado no es español.

La búsqueda usa un beam acotado y conserva como máximo doce alternativas por slot. Puntúa:

- score del highlight;
- compatibilidad entre rol y slot;
- cercanía a la duración objetivo;
- estado aprobado frente a pendiente;
- diversidad de activos y fuentes;
- penalización de repetición.

Los candidatos rechazados se excluyen y los empates se resuelven por ID estable. Una regeneración conserva los elementos bloqueados. Si no existe material compatible para un slot obligatorio, el slot permanece vacío y se añade `sequence_required_slot_missing`; nunca se inserta material incompatible para ocultar el faltante.

Cada elemento conserva candidato, activo, ruta, rango temporal, rol, score, motivos, orden, estado manual y bloqueo. El reemplazo selecciona la mejor alternativa compatible que todavía no se usa.

## IPC y editor

Los comandos Tauri cubren listado, guardado, duplicación, importación, exportación y eliminación de arquetipos, además de generación, actualización y sustitución en planes. La eliminación se bloquea si un trabajo aún referencia el arquetipo.

El editor de revisión ofrece selector, duración, relación de aspecto, JSON asistido, duplicación, importación/exportación, generación, reordenamiento, bloqueo, cambio de rol, eliminación y sustitución. Cada mutación se reenvía a Rust, donde se normaliza y valida contra los candidatos persistidos antes de guardar.

Las cadenas visibles y los códigos de error tienen forma equivalente en `en`, `es`, `de`, `fr`, `ja`, `ko`, `ru` y `zh`. La interfaz se traduce en las ocho locales; la semántica narrativa permanece limitada a español.

## Pruebas

El crate cubre esquemas, integrados, CRUD e IDs, rechazo/aprobación, idioma, slots faltantes, señales visuales, bloqueos, sustitución, alternancia de fuentes y determinismo. `analysis-engine` prueba la apertura de trabajos heredados. `test:analysis` y `test:sequencing` verifican registro IPC, montaje del editor, capacidades, paridad de locales y ausencia de acceso Lua desde React.
