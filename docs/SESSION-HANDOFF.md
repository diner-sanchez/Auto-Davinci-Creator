# Handoff de sesión — Auto-Davinci-Creator

Última actualización: 2026-08-07

## Punto exacto de reanudación

- Workspace: `D:\Code\PoliticCreatorPro`
- Rama activa: `refactor/phase-2-resolve-only`
- Último commit funcional: `7f76e37` — `feat: add Media Pool and timeline explorer`
- Base de la Fase 3: `f608b0c` — handoff posterior al baseline Resolve-only
- Línea base original: `15eddb9` (`main`, `origin/main`, `upstream/main`)
- Estado al terminar `7f76e37`: árbol limpio, sin push ni PR

Al comenzar otra sesión:

```powershell
Set-Location D:\Code\PoliticCreatorPro
git status --short --branch
git log -3 --oneline --decorate
```

No cambiar a `main` para continuar el trabajo. La próxima implementación debe
partir de `7f76e37` en una rama nueva cuando se autorice el incremento.

## Numeración única de fases

Todo el repositorio usa desde ahora esta secuencia canónica:

| Fase | Resultado |
|---|---|
| 0 | Auditoría técnica |
| 1 | Baseline reproducible de Windows x64 |
| 2 | Producto exclusivo Windows x64 + DaVinci Resolve |
| 3 | Explorador de Media Pool y timelines |
| 4 | Pipeline de análisis básico |
| 5 | Selección básica de highlights |
| 6 | Sistema de arquetipos |
| 7 | Escritura no destructiva en timeline |
| 8 | Análisis multimodal avanzado |
| 9 | Endurecimiento y distribución final |

No se utilizarán numeraciones paralelas como «fase del fork» y «fase
funcional».

## Trabajo completado

- Fase 0 (`11f342c`): auditoría y baseline técnico.
- Fase 1 (`68b280a`): build Windows reproducible e instalador NSIS unsigned.
- Fase 2 (`b567b6d`): retirada de Adobe, CLI, standalone y macOS/Linux;
  conservación de Resolve, motor local, documentos y actualizador Windows.
- Fase 3 (`7f76e37`): explorador de carpetas y archivos de Media Pool,
  timelines, metadatos, selección persistente y validación de solo lectura.

Contrato operativo vigente:

```text
React/TypeScript -> Tauri IPC -> Rust -> HTTP 127.0.0.1:56002 -> Lua -> Resolve
                               -> crates locales de análisis
```

El frontend no llama directamente al servidor Lua. Los handlers incorporados
en la Fase 3 son `GetMediaPoolFolders`, `GetFolderContents`, `GetTimelines` y
`ValidateExplorerSelection`.

## Verificación realizada

- `npm run test:media-explorer`: correcto.
- Sintaxis de `autosubs_core.lua` con `fuscript.exe`: correcta.
- `npm run build:web`: correcto, 2686 módulos.
- Workspace Rust sin los dos tests bloqueados por fixtures: 72 correctos,
  1 ignorado y 2 filtrados.
- Suite completa: 7 tests de aplicación correctos y 2 fallidos únicamente por
  ausencia de `test-audio.wav` y `jfk.wav`.
- `npm run build:win`: correcto; NSIS unsigned generado.

La evidencia está en `docs/phase-3/test-evidence.md`.

## Deuda y límites conocidos

1. Falta validar el explorador contra un proyecto real de Resolve. Requiere
   autorización explícita, launcher externo y proyecto desechable.
2. Los dos fixtures WAV ausentes impiden que la suite completa quede verde. No
   deshabilitar las pruebas ni añadir medios sin procedencia/licencia definida.
3. Persisten warnings conocidos de Rust, CSS y tamaño del bundle.
4. `npm` reportó vulnerabilidades que deben clasificarse antes de actualizar
   dependencias de forma masiva.
5. ADR-0002 todavía describe superficies retiradas y debe actualizarse antes
   de implementar el motor de análisis.
6. No se ha instalado ni ejecutado el instalador generado.

## Siguiente incremento

La siguiente etapa es la **Fase 4: pipeline de análisis básico**. El plan
completo está en `plans/phase-4-basic-analysis-pipeline.md`.

Orden inmediato recomendado:

1. actualizar y decidir ADR-0002;
2. caracterizar el motor de transcripción existente;
3. crear contratos puros y serializables de activo, huella, trabajo, etapa y
   resultado;
4. añadir persistencia, invalidación de caché, cancelación y reanudación;
5. adaptar preprocesamiento y transcripción existentes;
6. incorporar planos, señales de audio y segmentación semántica determinista;
7. exponer seguimiento, cancelación y reintento en la interfaz.

No forman parte de la Fase 4: puntuación de highlights, arquetipos, escritura en
timelines, modelos visuales/multimodales ni galería comunitaria de presets.

## Restricciones que deben mantenerse

- No hacer push, PR, force-push ni rebase destructivo sin solicitud explícita.
- No modificar `origin/main` ni `main`.
- No instalar dependencias, launcher o producto fuera del workspace sin
  autorización explícita.
- No tocar proyectos de producción de Resolve.
- Tratar fallos de pruebas como hallazgos; no ocultarlos con cambios
  funcionales.
- Preservar los documentos históricos de Fase 0 y Fase 1.
- Mantener sincronizadas las ocho locales ante cualquier cambio visible.

## Prompt breve para la próxima sesión

> Continúa desde `docs/SESSION-HANDOFF.md` y el plan de Fase 4. Verifica rama,
> HEAD y árbol. No hagas push, PR, instalaciones ni cambios fuera del workspace.
> Empieza actualizando ADR-0002 y creando contratos puros del pipeline, sin
> modificar la API Lua ni escribir en Resolve.
