# Evidencia de pruebas — explorador de Media Pool y timelines

- Fecha: 2026-08-07
- Host: Windows x64
- Base: `f608b0c`
- Rust: `rustc 1.97.1`
- Node: `v24.11.1`
- npm: `11.19.0`

## Contrato del explorador

Comando:

```powershell
Set-Location AutoSubs-App
npm run test:media-explorer
```

Resultado: correcto. La prueba confirma los cuatro handlers Lua, su despacho
HTTP, los wrappers TypeScript, la ausencia de acceso directo al puerto Lua
desde el frontend y la paridad de claves en las ocho locales.

## Sintaxis Lua

Se compiló `autosubs_core.lua` mediante `loadfile` usando el intérprete
`fuscript.exe` instalado con DaVinci Resolve 21. No se ejecutó el módulo ni se
accedió a ningún proyecto.

Resultado: `autosubs_core.lua syntax OK`.

## Frontend

Comando:

```powershell
npm run build:web
```

Resultado: correcto; TypeScript sin errores y Vite transformó 2686 módulos.
Persisten los avisos ya conocidos de CSS generado, importación mixta y bundle
superior a 500 kB.

## Workspace Rust

La suite se ejecutó dentro del entorno normalizado de
`scripts/windows-build-common.ps1`.

- Suite completa: 7 tests de aplicación correctos y 2 fallidos exclusivamente
  porque no existen `src-tauri/tests/data/test-audio.wav` y
  `src-tauri/tests/data/jfk.wav`.
- Suite excluyendo esos dos casos: correcta; 72 tests correctos, 1 ignorado y
  2 filtrados.

También se confirmó que una invocación de Cargo fuera del entorno soportado
elige erróneamente `Visual Studio 18 2026` con el CMake del `PATH`. El script de
build evita esa variación fijando Ninja; no se modificó el producto para ocultar
el problema de entorno.

## Build Windows soportado

Comando:

```powershell
npm run build:win
```

Resultado: correcto. Se generó un NSIS unsigned sin instalarlo:

- ruta: `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`
- tamaño: `69,097,615` bytes
- SHA-256: `EE76B8029576FD71499F8E1BABDDC116461878E42FA8B27307ED387383150552`

Persisten los warnings conocidos de lifetimes, structs JSON no construidos,
CSS, tamaño del bundle y `__TAURI_BUNDLE_TYPE`.

## Prueba pendiente

No se lanzó la aplicación ni se instaló el launcher y no se consultó un
proyecto real de Resolve. El smoke test requiere autorización explícita, un
proyecto desechable y escritura fuera del workspace para instalar el launcher.
