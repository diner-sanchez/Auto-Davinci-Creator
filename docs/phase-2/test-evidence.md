# Evidencia de pruebas — Fase 2

- Fecha: 2026-08-06
- Host: Windows x64
- Rust: `rustc 1.97.1`, Cargo `1.97.1`
- Node: `v24.11.1`, npm `11.19.0`
- CMake: `3.29.2`, Ninja `1.12.1`
- Vulkan SDK: `1.4.350.0`

| Comando / control | Duración | Resultado |
|---|---:|---|
| `npm install --package-lock-only --ignore-scripts` | 2.8 s | lockfile actualizado; sin instalación ni scripts; auditoría: 9 vulnerabilidades (1 baja, 3 moderadas, 5 altas) |
| `npm run build:web` | 11.7 s | éxito; 2685 módulos; warnings CSS/chunk preexistentes |
| `cargo test -p transcription-engine --no-default-features --features windows` | 19.7 s | éxito; 60 passed, 1 ignored |
| `cargo test --workspace --no-default-features --features windows` | 77.8 s | parcial: 7 tests app pasan, 2 fallan por fixtures ausentes; compilación/suites restantes se preparan |
| `npm run build:win` final | 344.4 s | éxito; release Rust + NSIS unsigned |
| inspección de `C:\ct\release\nsis\x64\installer.nsi` | local | solo recursos Resolve; ninguna instrucción Adobe/CEP |
| `git diff --check` | local | éxito |

## Artefacto

- Ruta: `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`
- Tamaño: `69,077,623` bytes
- SHA-256: `88DDDDB741DB46C209F6047CF254464AD1FE41B1DFA5776912751CCEBF14ADDA`

## Fallo de workspace documentado

Los tests `transcribe_audio_smoke` y `transcribe_audio_with_vad` buscan respectivamente:

- `src-tauri/tests/data/test-audio.wav`
- `src-tauri/tests/data/jfk.wav`

Ambos archivos faltan en el checkout, por lo que FFmpeg devuelve `No such file or directory`. No se añadieron medios inventados ni se deshabilitaron tests. El motor aislado pasa completo y el build release termina correctamente.

## Warnings conservados

- lifetime elidido en `diarize::plda` y `transcription-engine::whisper`;
- structs JSON sin construir en el binario;
- warning Tauri `__TAURI_BUNDLE_TYPE` para updater;
- CSS minifier y chunk JavaScript mayor de 500 kB.

No se aplicaron cambios funcionales para ocultarlos.
