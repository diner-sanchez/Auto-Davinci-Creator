use crate::transcription_api::{FrontendTranscribeOptions, transcribe_audio};
use tauri::test::{mock_builder, mock_context, noop_assets};

#[cfg(test)]
mod tests {
    use super::*;

    static TRANSCRIPTION_SMOKE_LOCK: tokio::sync::Mutex<()> =
        tokio::sync::Mutex::const_new(());

    // GitHub's hosted Windows runners do not expose a hardware GPU. Keep these
    // inference-path smoke tests on CPU; GPU selection has dedicated unit tests.
    const SMOKE_USE_GPU: bool = false;

    fn synthetic_smoke_wav(name: &str, frequency_hz: f32) -> (tempfile::TempDir, String) {
        let fixture = tempfile::tempdir().expect("failed to create synthetic audio directory");
        let path = fixture.path().join(name);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec)
            .expect("failed to create synthetic smoke WAV");
        for sample_index in 0..(16_000 * 2) {
            let time = sample_index as f32 / 16_000.0;
            let envelope = if sample_index % 8_000 < 6_000 { 0.15 } else { 0.0 };
            let sample = (std::f32::consts::TAU * frequency_hz * time).sin()
                * envelope
                * i16::MAX as f32;
            writer
                .write_sample(sample as i16)
                .expect("failed to write synthetic smoke sample");
        }
        writer.finalize().expect("failed to finalize synthetic smoke WAV");
        let path = path.to_string_lossy().into_owned();
        (fixture, path)
    }

    // run with cargo test transcribe_audio_smoke -- --nocapture
    #[tokio::test(flavor = "multi_thread")]
    async fn transcribe_audio_smoke() {
        let _smoke_guard = TRANSCRIPTION_SMOKE_LOCK.lock().await;
        let app = mock_builder()
            .plugin(tauri_plugin_shell::init())
            .build(mock_context(noop_assets()))
            .expect("failed to build test app");
        let handle = app.handle().clone();

        // This is an inference-path smoke, not an accuracy benchmark. A
        // deterministic generated waveform keeps it hermetic and license-free.
        let (_fixture, wav) = synthetic_smoke_wav("test-audio.wav", 220.0);

        let options = FrontendTranscribeOptions {
            audio_path: wav,
            offset: None,
            model: "tiny.en".into(),
            lang: Some("en".into()),
            translate: Some(false),
            target_language: None,
            enable_dtw: Some(false),
            enable_gpu: Some(SMOKE_USE_GPU),
            enable_diarize: Some(false),
            enable_forced_alignment: Some(false),
            max_speakers: None,
            density: None,
            max_lines: None,
            custom_max_chars_per_line: None,
            text_case: None,
            remove_punctuation: None,
            censored_words: None,
            custom_prompt: None,
            asr_model_path: None,
            vad_model_path: None,
            diarize_segment_path: None,
            diarize_embedding_path: None,
            aligner_model_dir: None,
        };

        let res = transcribe_audio(handle, options).await;
        assert!(res.is_ok(), "transcription failed: {:?}", res.err());
    }

    // Runs transcription while ensuring VAD and diarization models are present.
    // run with: cargo test transcribe_audio_with_vad -- --nocapture
    #[tokio::test(flavor = "multi_thread")]
    async fn transcribe_audio_with_vad() {
        let _smoke_guard = TRANSCRIPTION_SMOKE_LOCK.lock().await;
        let app = mock_builder()
            .plugin(tauri_plugin_shell::init())
            .build(mock_context(noop_assets()))
            .expect("failed to build test app");
        let handle = app.handle().clone();

        let (_fixture, wav) = synthetic_smoke_wav("vad-audio.wav", 330.0);

        let options = FrontendTranscribeOptions {
            audio_path: wav,
            offset: None,
            model: "tiny.en".into(),
            lang: Some("en".into()),
            translate: Some(false),
            target_language: None,
            enable_dtw: Some(true),
            enable_gpu: Some(SMOKE_USE_GPU),
            enable_diarize: Some(true),
            enable_forced_alignment: Some(false),
            max_speakers: None,
            density: None,
            max_lines: None,
            custom_max_chars_per_line: None,
            text_case: None,
            remove_punctuation: None,
            censored_words: None,
            custom_prompt: None,
            asr_model_path: None,
            vad_model_path: None,
            diarize_segment_path: None,
            diarize_embedding_path: None,
            aligner_model_dir: None,
        };

        let res = transcribe_audio(handle, options).await;
        assert!(res.is_ok(), "VAD transcription failed: {:?}", res.err());
    }
}
