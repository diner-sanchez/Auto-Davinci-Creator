# Evidencia de pruebas — Fase 6

Fecha: 2026-08-07

## Entorno reproducido

- Windows x64, Rust/Cargo 1.97.1, Node.js 24.11.1 y npm 11.19.0.
- CMake 3.29.2, Ninja 1.12.1 y el sidecar FFmpeg fijado por el proyecto.
- Build soportado exclusivamente mediante `npm run build:win`.
- No se ejecutó `npm run setup-resolve` ni se escribió fuera del workspace para
  instalar la integración de Resolve.

## Verificaciones de la implementación

| Comando | Resultado |
| --- | --- |
| `cargo test -p archetype-engine` | 12 pruebas aprobadas: esquemas, arquetipos integrados, duración y formatos, persistencia, importación, migración, regeneración, locks, alternancia, determinismo y slots incompletos. |
| `cargo test -p analysis-engine` | 11 pruebas aprobadas, incluida la deserialización de trabajos anteriores sin los campos de secuenciación. |
| `cargo test -p highlight-engine` | 4 pruebas aprobadas. |
| `cargo test --workspace --no-default-features --features windows` | Workspace completo aprobado; todos los paquetes finalizaron correctamente y la única prueba de red continuó ignorada por diseño. |
| `npm run test:sequencing` | Contrato aprobado: 9 comandos Tauri, 9 capacidades de UI, invariantes de backend, dependencias Cargo, documentación y paridad de 8 locales. |
| `npm run test:analysis` | Contrato aprobado: 19 comandos y 8 locales. |
| `npm run test:media-explorer` | Contrato aprobado: 4 endpoints y 8 locales. |
| `npm run test:windows-installer` | Contrato de instalador y versión beta aprobado. |
| `npm run build:web` | TypeScript y Vite aprobados. |
| `npm run build:win` | Build e instalador NSIS aprobados en 355,7 s. |

El workspace no contenía los dos WAV que consumen los smoke tests históricos de
transcripción. Para no omitirlos, se crearon fixtures WAV temporales a partir
del corpus CC0 usado por la evaluación, se ejecutó la suite y se eliminaron los
fixtures y sus snapshots al terminar. Una primera ejecución concurrente encontró
la carrera histórica `Model download cancelled`; con la caché ya preparada, la
repetición exacta del comando aprobó el workspace completo.

El instalador resultante es
`C:\ct\release\bundle\nsis\AutoSubs_3.8.1-beta.1_x64-setup.exe`, con SHA-256
`8569f9a080a0487b2ef7c668624f3bf81a49b08794cc6f4b8cfa789f22bd2806`.

Las advertencias no bloqueantes conservadas son las ya presentes sobre CSS y
tamaño de chunks en Vite, lifetimes y estructuras no usadas en Rust, y la
variable opcional `__TAURI_BUNDLE_TYPE` durante el empaquetado. El chequeo global
`cargo fmt --all -- --check` expone deuda de formato previa, incluida en código
vendorizado y archivos no modificados por esta fase; los archivos Rust nuevos sí
se formatearon con `rustfmt` para evitar una reescritura masiva ajena al plan.

## Evaluación VibeVoice-ASR

El protocolo, hashes, revisiones, comandos y resultados completos están en
[la evaluación](vibevoice-asr-evaluation.md) y en el
[resultado canónico](../../evaluation/vibevoice-asr/results.json).

- Corpus: 606,862 s de Common Voice 17.0 Spanish, licencia CC0, 3 hablantes
  anónimos y 91 turnos. Los 30 audios únicos se repitieron de forma balanceada;
  esta limitación está declarada y no se presenta como diversidad adicional.
- VibeASR.cpp oficial, corpus completo: cierre reproducible con
  `0xC0000409` dentro del búfer acústico VAE; no produjo transcripción puntuable.
- VibeASR.cpp, muestra diagnóstica de 60 s sin contexto: WER 16,67 %, error de
  hablante 100 %, error temporal medio 26,37 s, recall geográfico 100 % y RTF
  0,7904. Con contexto geográfico produjo salida vacía y WER 100 %.
- Baseline Whisper `base` más la diarización vigente, corpus completo: WER
  16,60 %, error de hablante 0 %, error temporal medio 1,221 s, recall
  geográfico 100 % y RTF de proceso 0,0529.

VibeVoice-ASR se rechazó para integración: no superó los umbrales ni la
estabilidad del baseline, por lo que no se añadieron modelos, recursos de
instalador, ADR ni una segunda ruta de inferencia. Los más de 4 GB de modelos,
compilaciones, corpus y salidas temporales se eliminaron; los scripts fijados en
`evaluation/vibevoice-asr` permiten reproducirlos.

