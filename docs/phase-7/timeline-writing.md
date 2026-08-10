# Fase 7 — escritura transaccional en timeline

## Resultado

La propuesta de Fase 6 puede publicarse como primer montaje editable sin modificar el timeline original. El editor elige entre:

- crear una timeline vacía;
- duplicar el timeline asociado al trabajo y añadir la secuencia al final.

La interfaz muestra nombre, modo, duración, número de clips, advertencias y token de preflight antes de habilitar la confirmación. React solo usa los comandos Tauri `preflight_sequence_timeline` y `publish_sequence_timeline`.

## Preflight Rust

El crate puro `timeline-engine`:

- ordena la secuencia por `order`;
- rechaza nombres vacíos, frame rates no finitos, IDs ausentes y rangos inválidos;
- comprueba que el final no exceda la duración conocida del activo;
- convierte el intervalo temporal semiabierto `[start, end)` al rango Resolve inclusivo `floor(start * fps)..ceil(end * fps) - 1`;
- calcula posiciones contiguas en frames del timeline;
- conserva la advertencia de secuencia narrativa incompleta sin inventar material;
- genera un SHA-256 del preflight completo.

El adaptador Tauri vuelve a construir el preflight al confirmar. Rechaza un token obsoleto, un frame rate distinto al timeline elegido y cualquier intento de duplicar un timeline diferente al asociado con el análisis.

## Transacción Resolve

`autosubs_core.lua` contrasta el contrato con la documentación instalada de Resolve y usa únicamente estas APIs documentadas: `GetUniqueId`, `CreateEmptyTimeline`, `DuplicateTimeline`, `SetCurrentTimeline`, `AppendToTimeline`, `GetSourceStartFrame`, `GetSourceEndFrame`, `GetStart`, `GetEnd`, `AddMarker`, `GetMarkers` y `DeleteTimelines`.

El algoritmo es:

1. actualizar proyecto y Media Pool;
2. resolver todos los IDs de medios y el timeline fuente antes de mutar;
3. crear o duplicar el destino;
4. comprobar que su frame rate coincide con el preflight;
5. insertar cada fragmento en una llamada aislada;
6. verificar ID de medio, In/Out inclusivos y posición real devuelta por Resolve;
7. añadir y volver a leer un marcador azul cuyo `customData` es el token;
8. devolver un recibo por clip solo si todo coincide.

Si cualquier inserción, rango o marcador falla, se restaura el timeline anterior y se elimina el destino completo. Si Resolve impide eliminarlo, se conserva como `[INCOMPLETO] ...` para que el editor pueda localizarlo y limpiarlo manualmente. Una respuesta de error indica si `rolledBack` fue efectivo.

## Pistas y colisiones

El modo nuevo escribe sobre una timeline vacía. El modo duplicado comienza en `GetEndFrame()`, por lo que no solapa clips existentes. Resolve conserva el vínculo y la organización A/V del medio al procesar `AppendToTimeline`. Si las pistas no admiten la inserción, la operación se detiene, clasifica el bloqueo cuando todas las pistas relevantes están cerradas y ejecuta rollback.

No se implementa escritura destructiva sobre una timeline existente ni reemplazo in situ. La selección manual de pistas para el montaje editorial queda fuera de esta fase; los subtítulos mantienen su selector de pista heredado.

## Trazabilidad y persistencia

El recibo contiene:

- token de preflight;
- ID y nombre del timeline creado;
- revisión de la secuencia;
- conteos de fragmentos y marcadores;
- por cada fragmento: IDs de secuencia, Media Pool y Timeline Item, In/Out, `recordFrame` y frame del marcador;
- fecha de publicación añadida por Rust.

Después de una respuesta completa, Rust añade un `TimelineWriteRecord` a `AnalysisJob.timeline_writes` y persiste el trabajo atómicamente. Los trabajos anteriores se abren con historial vacío mediante `serde(default)` y se actualizan al esquema 3.

Antes de persistir, Rust vuelve a comprobar token, timeline, estado, conteos e
identidad/rangos de cada clip del recibo. Un token ya publicado no puede
ejecutarse de nuevo, lo que evita timelines duplicadas por reintentos
accidentales.

## Smoke real

`AutoSubs-App/scripts/resolve-phase-7-smoke.lua` crea un proyecto desechable, importa un MP4 sintético de 72 frames, valida escritura nueva, duplicación y rollback después de una inserción parcial, cierra el proyecto sin guardarlo y lo elimina. El runner nunca usa un proyecto o medio de producción.

La evidencia exacta de compilación, pruebas y Resolve se mantiene en [test-evidence.md](test-evidence.md).
