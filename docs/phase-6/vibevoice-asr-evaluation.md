# Evaluación de VibeVoice-ASR BitNet

## Decisión

**Rechazado para integración.** No se prepara una ADR de proveedor opcional y no se añade ningún peso a `models.json`, Tauri ni al instalador. El runtime oficial no procesó el corpus completo, no produjo `Who/When/What` válido en la ventana diagnóstica y quedó por debajo de Whisper Base en los umbrales fijados.

## Alcance y fuentes

Se evaluó [VibeVoice-ASR](https://huggingface.co/microsoft/VibeVoice-ASR) exclusivamente como ASR. TTS y clonación de voz permanecen fuera del producto. El runtime fue [microsoft/VibeASR.cpp](https://github.com/microsoft/VibeASR.cpp) en el commit `5cbce71c65911a7e10639ac13b6ab6929e4c8f9e`, compilado con GCC/MinGW porque upstream no admite MSVC.

El [fork comunitario](https://github.com/vibevoice-community/VibeVoice) no se incorporó: mezcla TTS y ASR sobre Python/PyTorch y fija una superficie pesada de dependencias en su [pyproject](https://raw.githubusercontent.com/vibevoice-community/VibeVoice/main/pyproject.toml). Solo se registró el commit `07cb79feadd2d3fd7f47530d4c964a12857936a0` como evidencia.

Los pesos de `microsoft/VibeVoice-ASR-BitNet`, revisión `66e78021ab8f5f06133d1ab421ba4d348bda97c9`, fueron:

| Archivo | Bytes | SHA-256 |
|---|---:|---|
| `vibeasr-lm-i2_s-embed-q6_k.gguf` | 992.877.600 | `fbe273d8dc2f2433bb25f849e19d77ea65aaa2188d12c20cee987ab6f321e002` |
| `vibeasr-vae-encoder-i8_s.gguf` | 703.080.064 | `4941c82608c253ec066b5cc74d3dd11a5c8fef96cccbc5b87359ef0fe4338df6` |

## Corpus reproducible

La fuente es [Common Voice 17.0 español](https://huggingface.co/datasets/Thermostatic/CommonVoice-17.0-Spanish), CC0-1.0, ref `refs/convert/parquet`, commit `8a726f5dedaf73ce1ad66be4d6575b8f2b4cf1c0`, archivo `default/train/0000.parquet`:

- 484.748.571 bytes;
- SHA-256 `bb057bc5c357c7a0601e57ec207e6689dfc48cedfbd7d8378f676f5f0071ba42`;
- 606,862 s, tres voces seudónimas y 91 turnos round-robin;
- 30 clips únicos repetidos de forma balanceada para alcanzar diez minutos;
- “Colombia” y “Venezuela” como términos geográficos de contexto;
- ninguna búsqueda ni intento de identificación de colaboradores.

La repetición reduce la diversidad del WER y se considera una limitación. Ambos motores recibieron los mismos turnos: PCM mono 24 kHz para Vibe y una conversión PCM mono 16 kHz para el motor actual.

## Entorno

- AMD Ryzen 9 7940HS, 8 núcleos/16 hilos, 33.522.008.064 bytes de RAM física.
- Windows x64, CMake 3.29.2, GCC 13.2.0, FFmpeg 8.1.2 y PyArrow 25.0.0.
- Vibe: 8 threads, sampling 0,7/top-p 0,9, `--prompt-format json`.
- Baseline: el ejemplo release de `transcription-engine` con features `windows`, modelo `base`, idioma `es`, diarización activa y máximo tres hablantes. Se hizo warm-up antes de medir.

## Resultados

El archivo canónico y legible por máquina es `evaluation/vibevoice-asr/results.json`.

| Métrica | Whisper Base + diarización, 606,862 s | Vibe, corpus completo |
|---|---:|---:|
| Finalización | Sí | No, `0xC0000409` |
| Salida válida | Sí, 120 segmentos | No |
| WER normalizado | 16,60 % | No medible; salida vacía |
| Error de hablante | 0,00 % | No medible |
| Error temporal medio | 1,221 s | No medible |
| Tiempo de proceso | 32,123 s | 2,673 s hasta el aborto |
| RTF de proceso | 0,0529 | No medible |
| Pico de RAM | 420,2 MB | 2,31 GB antes del aborto |
| Pesos/caché | 180,4 MB | 1.696,0 MB |
| Sonda de carga | 1,715 s | 1,330 s en diagnóstico |

Vibe abortó en `VAE acoustic encoding` con `GGML_ASSERT(ctx->mem_buffer != NULL)`. Para obtener diagnóstico se limitó la entrada al primer minuto:

| Métrica, primer minuto | Whisper | Vibe sin contexto | Vibe con `Colombia,Venezuela` |
|---|---:|---:|---:|
| WER | 6,67 % | 16,67 % | 100,00 % |
| Error de hablante | 0,00 % | 100,00 % | 100,00 % |
| Error temporal medio | 1,572 s | 26,370 s | Sin salida |
| Hotword recall | 100 % | 100 % | 0 % |
| `Who/When/What` válido | n/a | No | No |
| RTF interno | n/a | 0,7904 | 0,6329 |
| Pico de RAM | n/a | 15,13 GB | 15,13 GB |

Sin contexto, el modelo devolvió texto plano e ignoró las claves solicitadas. Con contexto terminó con EOS y salida vacía. El efecto de hotwords es una sola corrida estocástica y no se interpreta como estimación estadística; sí demuestra falta de robustez. El corpus no contiene un nombre de persona política, por lo que ese subcaso queda sin cobertura.

## Umbrales

| Criterio | Exigencia | Resultado |
|---|---|---|
| Corpus completo | Sin cierres ni salidas inválidas | Falla |
| WER | Mejora relativa >= 10 % | Falla: −150 % relativo en diagnóstico |
| Hablantes | No empeorar más de 5 puntos | Falla: +100 puntos en diagnóstico |

La evaluación queda cerrada como rechazo. Los scripts, revisiones, hashes y resultados agregados se conservan; `_work`, pesos, corpus, clones, cachés y salidas crudas se eliminan tras la verificación final.
