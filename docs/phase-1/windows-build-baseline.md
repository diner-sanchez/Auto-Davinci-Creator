# Línea base reproducible de build Windows x64

Fecha: 2026-08-06 (`America/Bogota`). Rama: `chore/phase-1-windows-build`. Base funcional: `11f342c`.

## Contratos

| Comando | Resultado esperado |
|---|---|
| `npm run setup:win` | Valida el entorno, ejecuta los dos `npm ci` y prepara FFmpeg con checksum |
| `npm run build:win` | Genera un NSIS local sin Authenticode ni artefactos updater |
| `npm run build:win:signed` | Conserva Certum y firma Tauri; falla antes de compilar si faltan credenciales |

El preflight usa Visual Studio Build Tools 2022 x64, Ninja con MSVC, Rust estable `x86_64-pc-windows-msvc`, LLVM/libclang, Vulkan SDK completo y `C:\ct`. Ninja es obligatorio: el generador MSBuild de Visual Studio falla en el subproyecto anidado `vulkan-shaders-gen` con `MSB6003 DirectoryNotFoundException` sobre sus `.tlog`, incluso con un solo job.

`beforeBuildCommand` queda limitado al frontend web. Windows, macOS y Linux construyen Adobe explícitamente antes de Tauri para conservar el recurso CEP en todos los paquetes existentes.

FFmpeg queda fijado a:

- release: `V8.0.0`;
- activo: `ffmpeg-x86_64-pc-windows-msvc.zip`;
- tamaño publicado: 36,814,468 bytes;
- SHA-256 del ZIP: `4bfa6b3f3e4eac124cd9141d43e2819abb050b33c2fdc6e30b180b5e0b34281a`;
- SHA-256 del ejecutable extraído: `152331b6f2c4d8c7c7818b7a01ea5d1695ffb0102615ee64893697cbe18797d2`;
- sidecar Tauri: `src-tauri/binaries/ffmpeg-x86_64-pc-windows-msvc.exe`.

## Evidencia local

Entorno observado: Rust/Cargo 1.97.1, Node 24.11.1, npm 11.19.0, CMake 3.29.2, Ninja 1.12.1, LLVM 22, Vulkan SDK 1.4.350.0 y Visual Studio Build Tools 2022 17.x.

| Comando o prueba | Duración | Resultado |
|---|---:|---|
| `npm run setup:win` | 62.9 s | Éxito; 557 paquetes Adobe, 534 paquetes app y FFmpeg verificado |
| `npm run build:web` | 12.6 s | Éxito; bundle principal 1,503.20 kB (414.92 kB gzip) |
| pruebas del motor + `cargo test --workspace --no-default-features --features windows` | 331.3 s | Éxito; motor 60 aprobadas/1 ignorada y workspace 12 adicionales, 0 fallos |
| release Rust aislado con Ninja/MSVC | 429.4 s | Éxito; confirmó la corrección del bloqueo CMake/MSBuild |
| `npm run build:win` | 490.2 s | Éxito; Adobe, web, release Tauri y NSIS unsigned |
| `npm run build:win:signed` sin credenciales | 6.2 s | Fallo esperado antes de compilar; certificado Certum ausente |
| repetición final de ambas suites Cargo con caché Ninja | 28.3 s | Éxito; mismos conteos, 0 fallos |

Artefacto local:

- ruta: `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`;
- tamaño: 69,477,332 bytes;
- SHA-256: `923c4060fc88b59cb339f6a29fda78a481f80bd52db4effba8b86aa2d98cfb6a`;
- Authenticode: `NotSigned`, sin certificado firmante;
- updater: no se generaron `.sig` ni `*.nsis.zip`;
- staging: contiene `ffmpeg.exe`, `resources/AutoSubs.lua` y `resources/com.autosubs.adobe/CSXS/manifest.xml`.

La comparación SHA-256 entre origen y staging fue idéntica para el ejecutable FFmpeg, `AutoSubs.lua` y el manifiesto CEP. No se ejecutó el instalador para realizar esta comprobación.

## Warnings y verificaciones pendientes

- Se conservan los warnings web de Tailwind/CSS, chunk de 1.5 MB e importación mixta de `resolve-api.ts` registrados en Fase 0.
- Cargo conserva la clave de manifiesto `[env]` no utilizada, lifetimes elididos, un import no utilizado y tipos JSON no construidos.
- Adobe imprime `readlink EINVAL` cuando el destino CEP ya es un directorio; es no fatal y el manifiesto copiado fue validado.
- Tauri advierte que no encontró `__TAURI_BUNDLE_TYPE`; el modo unsigned no usa updater, pero debe revisarse antes de certificar el flujo firmado.
- La instalación/inicio/desinstalación no se ejecutó sobre el perfil actual porque los hooks modificarían sus integraciones reales de Resolve y Adobe. Debe realizarse en Windows Sandbox o en un usuario desechable.
- El workflow `windows-build.yml` queda sujeto a su primera ejecución real en GitHub Actions al hacer push o abrir el pull request.
