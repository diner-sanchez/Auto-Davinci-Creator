# Evaluación aislada de VibeVoice-ASR

Esta carpeta contiene únicamente el protocolo reproducible de evaluación de
VibeVoice-ASR-BitNet. No forma parte de Tauri, del instalador, de `models.json`,
del puente Lua ni de la escritura en timelines.

La evaluación fija el runtime oficial `VibeASR.cpp`, los dos GGUF BitNet y sus
SHA-256 en `manifest.json`. `setup-runtime.ps1` compila con MinGW porque el
upstream rechaza MSVC. Todo el código, pesos, corpus y salidas temporales quedan
bajo `_work/` o en rutas ignoradas.

El fork comunitario de VibeVoice no se copia al producto: reúne TTS y ASR sobre
Python/PyTorch y fija dependencias pesadas (`torch`, `accelerate==1.6.0`,
`transformers==4.51.3`, `datasets==3.5.0`, `diffusers`, `gradio==5.50.0`, `av`
y `aiortc`). Solo se registra su revisión en el manifiesto para que la decisión
sea auditable.

## Flujo Windows x64

Desde PowerShell en esta carpeta:

```powershell
./setup-runtime.ps1
```

El corpus se construye con una muestra CC0 de Common Voice español, alternando
tres identificadores seudónimos sin intentar averiguar la identidad de ninguna
persona. Las métricas y la decisión se publican en `results.json` y
`../../docs/phase-6/vibevoice-asr-evaluation.md`; los artefactos temporales se
eliminan al terminar.

```powershell
./setup-corpus.ps1
```

El script fija `Thermostatic/CommonVoice-17.0-Spanish` en la revisión y shard
registrados en `manifest.json`, verifica sus 484.748.571 bytes y SHA-256, crea
un entorno Python aislado bajo `_work` y genera el WAV junto a su referencia.
Los `client_id` solo se usan durante la selección: la referencia persistida los
sustituye por `speaker-1`, `speaker-2` y `speaker-3`.

El shard distribuye diez clips por voz. Para alcanzar los diez minutos sin
descargar varios gigabytes, los 30 clips seleccionados se repiten en ciclos
balanceados. `reference.json` registra `repetitionIndex`, `uniqueClipCount` y
`clipsRepeatedToTargetDuration`; esta menor diversidad debe considerarse al
interpretar el WER.
