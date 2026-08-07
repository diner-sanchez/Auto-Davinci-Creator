# Fase 3 del fork — explorador de Media Pool y timelines

- Fecha: 2026-08-07
- Base: `f608b0c` (`docs: add session continuation handoff`)
- Correspondencia de producto: Fase 2 de `docs/product-spec.md`

## Alcance

La numeración interna del fork ya había usado «Fase 2» para consolidar la
superficie exclusiva Windows x64 + Resolve. Por eso este incremento se registra
como Fase 3 del fork, aunque implementa la Fase 2 funcional de la especificación
de producto.

El incremento incorpora una nueva superficie de solo lectura que permite:

- navegar el árbol jerárquico de carpetas de la Media Pool con IDs estables de
  Resolve;
- incluir o excluir subcarpetas al enumerar medios;
- buscar y seleccionar archivos, ver su estado online, propiedades normalizadas,
  marcadores y metadatos devueltos por Resolve;
- enumerar todos los timelines del proyecto con frame rate, resolución, rango y
  estado de sus pistas de video, audio y subtítulos;
- seleccionar y persistir una carpeta de origen y un timeline de destino;
- validar que ambos objetos sigan existiendo, que haya medios elegibles y
  advertir sobre medios offline o ausencia de pistas de video desbloqueadas.

## Contrato

El frontend no abre conexiones HTTP. Sus wrappers TypeScript invocan el comando
Tauri `resolve_bridge`, que conserva el flujo:

```text
React/TypeScript -> Tauri IPC -> Rust -> 127.0.0.1:56002 -> Lua -> Resolve
```

Se añadieron cuatro operaciones de lectura al protocolo Lua existente:

- `GetMediaPoolFolders`
- `GetFolderContents`
- `GetTimelines`
- `ValidateExplorerSelection`

La implementación usa exclusivamente métodos documentados en el `README.txt`
instalado con Resolve: `GetRootFolder`, `GetCurrentFolder`,
`Folder:GetSubFolderList`, `Folder:GetClipList`, IDs únicos, propiedades y
metadatos de `MediaPoolItem`, enumeración de timelines y lectura de pistas. No
se cambia la selección actual de Resolve ni se escribe en la Media Pool o en un
timeline.

## Límites

- La validación real contra un proyecto de Resolve queda pendiente de un smoke
  test explícitamente autorizado con un proyecto desechable.
- Los nombres de propiedades normalizadas dependen de las claves documentadas
  que devuelve Resolve; además se conserva la tabla completa de propiedades y
  metadatos en la respuesta para futuras ampliaciones.
- Este incremento no analiza medios ni crea timelines. Esas operaciones
  pertenecen a fases posteriores.

## Verificación

La evidencia reproducible se registra en `docs/phase-3/test-evidence.md`.
