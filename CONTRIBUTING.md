# Contribuir

Auto-Davinci-Creator admite Windows x64 y DaVinci Resolve como único host.

## Preparación

Requisitos: Node.js 22, npm, Rust estable MSVC `x86_64-pc-windows-msvc`, Visual Studio Build Tools 2022 con C++, CMake, LLVM/libclang y Vulkan SDK.

```powershell
cd AutoSubs-App
npm ci
npm run build:web
```

`npm run setup:win` valida los requisitos, ejecuta `npm ci` y prepara FFmpeg `V8.0.0` verificando SHA-256. No instala toolchains. `npm run build:win` importa el entorno VS 2022, usa Ninja, LLVM/Vulkan y `C:\ct` como target corto para producir un NSIS unsigned.

## Resolve de desarrollo

`npm run setup-resolve` genera `AutoSubs (Dev).lua` bajo el perfil Windows del usuario. Ese comando modifica una instalación externa y solo debe ejecutarse con consentimiento explícito y sobre un proyecto desechable.

El puente real es:

```text
React -> Tauri IPC -> Rust resolve_bridge -> HTTP localhost:56002 -> Lua -> Resolve
```

No añada métodos Resolve que no estén respaldados por documentación instalada o por el módulo Lua existente. Mantenga los errores cruzando el límite como `Result`/promesas rechazadas y actualice las ocho traducciones cuando cambie texto visible.

## Verificación mínima

```powershell
npm run build:web
cargo test --workspace --no-default-features --features windows
npm run build:win
```

Los tests Cargo y el build nativo deben ejecutarse desde el entorno inicializado por `scripts/windows-build-common.ps1`.
