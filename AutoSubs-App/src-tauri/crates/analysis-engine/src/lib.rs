use archetype_engine::{ArchetypeSelection, SequencePlan};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const SCHEMA_VERSION: u32 = 3;
pub const ANALYZER_VERSION: &str = env!("CARGO_PKG_VERSION");
const PARTIAL_HASH_BYTES: u64 = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum AnalysisError {
    #[error("{code}")]
    Typed {
        code: String,
        detail: Option<String>,
        recoverable: bool,
    },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("illegal transition from {from:?} to {to:?}")]
    IllegalTransition {
        from: AnalysisStage,
        to: AnalysisStage,
    },
}

impl AnalysisError {
    pub fn typed(
        code: impl Into<String>,
        detail: impl Into<Option<String>>,
        recoverable: bool,
    ) -> Self {
        Self::Typed {
            code: code.into(),
            detail: detail.into(),
            recoverable,
        }
    }

    pub fn code(&self) -> &str {
        match self {
            Self::Typed { code, .. } => code,
            Self::Io(_) => "analysis_io_error",
            Self::Json(_) => "analysis_invalid_json",
            Self::IllegalTransition { .. } => "analysis_illegal_transition",
        }
    }

    pub fn recoverable(&self) -> bool {
        match self {
            Self::Typed { recoverable, .. } => *recoverable,
            Self::Io(_) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaAssetSnapshot {
    pub id: String,
    pub resolve_id: String,
    pub name: String,
    pub path: PathBuf,
    pub folder_id: String,
    pub folder_path: String,
    pub kind: MediaKind,
    pub online: bool,
    pub duration_seconds: f64,
    pub frame_rate: Option<f64>,
    #[serde(default)]
    pub properties: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
    Compound,
    Image,
    Timeline,
    Unknown,
}

impl MediaAssetSnapshot {
    pub fn validate_local(&self) -> Result<(), AnalysisError> {
        if !self.duration_seconds.is_finite()
            || self.duration_seconds < 0.0
            || self.frame_rate.is_some_and(|rate| !rate.is_finite() || rate <= 0.0)
        {
            return Err(AnalysisError::typed(
                "analysis_asset_numeric_invalid",
                Some(self.id.clone()),
                false,
            ));
        }
        if !self.online {
            return Err(AnalysisError::typed("analysis_asset_offline", None, false));
        }
        if !matches!(
            self.kind,
            MediaKind::Video | MediaKind::Audio | MediaKind::Compound
        ) {
            return Err(AnalysisError::typed(
                "analysis_asset_incompatible",
                None,
                false,
            ));
        }
        if self.path.as_os_str().is_empty() {
            return Err(AnalysisError::typed(
                "analysis_asset_missing_path",
                None,
                false,
            ));
        }
        if !self.path.is_file() {
            return Err(AnalysisError::typed(
                "analysis_asset_not_found",
                Some(self.path.display().to_string()),
                true,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetFingerprint {
    pub schema_version: u32,
    pub canonical_path: String,
    pub size_bytes: u64,
    pub modified_unix_ms: u128,
    pub duration_millis: u64,
    pub partial_sha256: String,
    pub digest: String,
}

pub fn fingerprint(path: &Path, duration_seconds: f64) -> Result<AssetFingerprint, AnalysisError> {
    let canonical = path.canonicalize()?;
    let metadata = canonical.metadata()?;
    let modified = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| {
            AnalysisError::typed("analysis_invalid_modified_time", Some(e.to_string()), false)
        })?
        .as_millis();
    let mut file = File::open(&canonical)?;
    let size = metadata.len();
    let mut partial = Sha256::new();
    hash_range(&mut file, 0, PARTIAL_HASH_BYTES.min(size), &mut partial)?;
    if size > PARTIAL_HASH_BYTES {
        hash_range(
            &mut file,
            size.saturating_sub(PARTIAL_HASH_BYTES),
            PARTIAL_HASH_BYTES.min(size),
            &mut partial,
        )?;
    }
    let partial_sha256 = hex(&partial.finalize());
    let duration_millis = (duration_seconds.max(0.0) * 1000.0).round() as u64;
    let canonical_path = canonical.to_string_lossy().replace('/', "\\");
    let mut digest = Sha256::new();
    digest.update(canonical_path.to_lowercase().as_bytes());
    digest.update(size.to_le_bytes());
    digest.update(modified.to_le_bytes());
    digest.update(duration_millis.to_le_bytes());
    digest.update(partial_sha256.as_bytes());
    Ok(AssetFingerprint {
        schema_version: SCHEMA_VERSION,
        canonical_path,
        size_bytes: size,
        modified_unix_ms: modified,
        duration_millis,
        partial_sha256,
        digest: hex(&digest.finalize()),
    })
}

fn hash_range(
    file: &mut File,
    offset: u64,
    len: u64,
    hasher: &mut Sha256,
) -> Result<(), AnalysisError> {
    file.seek(SeekFrom::Start(offset))?;
    let mut limited = file.take(len);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let n = limited.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AnalysisConfig {
    pub model: String,
    pub language: Option<String>,
    pub enable_gpu: bool,
    pub enable_diarization: bool,
    pub shot_threshold: f64,
    pub audio_window_ms: u32,
    pub silence_threshold_db: f32,
    pub minimum_silence_ms: u32,
    pub minimum_segment_seconds: f64,
    pub maximum_segment_seconds: f64,
    pub segment_margin_ms: u32,
    pub force: bool,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            model: "base".into(),
            language: Some("auto".into()),
            enable_gpu: true,
            enable_diarization: false,
            shot_threshold: 0.35,
            audio_window_ms: 100,
            silence_threshold_db: -40.0,
            minimum_silence_ms: 500,
            minimum_segment_seconds: 3.0,
            maximum_segment_seconds: 30.0,
            segment_margin_ms: 250,
            force: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AnalysisStage {
    Discovered,
    Queued,
    Preprocessing,
    Transcribing,
    ShotDetection,
    AudioAnalysis,
    SemanticSegmentation,
    HighlightScoring,
    ReadyForReview,
    Failed,
    Cancelled,
}

impl AnalysisStage {
    pub fn can_transition_to(self, next: Self) -> bool {
        use AnalysisStage::*;
        matches!(
            (self, next),
            (Discovered, Queued)
                | (Queued, Preprocessing)
                | (Preprocessing, Transcribing)
                | (Transcribing, ShotDetection)
                | (ShotDetection, AudioAnalysis)
                | (AudioAnalysis, SemanticSegmentation)
                | (SemanticSegmentation, HighlightScoring)
                | (SemanticSegmentation, ReadyForReview)
                | (HighlightScoring, ReadyForReview)
                | (ReadyForReview, HighlightScoring)
                | (Failed, Queued)
                | (Cancelled, Queued)
        ) || (!matches!(self, ReadyForReview | Failed | Cancelled)
            && matches!(next, Failed | Cancelled))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StageRecord {
    pub analyzer_version: String,
    pub input_hash: String,
    pub output_hash: String,
    pub completed_at: DateTime<Utc>,
    pub duration_ms: u64,
    #[serde(default)]
    pub warnings: Vec<String>,
}

pub fn stage_input_hash<T: Serialize>(
    fingerprint: &AssetFingerprint,
    config: &T,
    stage_version: &str,
    dependencies: &[&StageRecord],
) -> Result<String, AnalysisError> {
    let mut hash = Sha256::new();
    hash.update(fingerprint.digest.as_bytes());
    hash.update(serde_json::to_vec(config)?);
    hash.update(stage_version.as_bytes());
    for dependency in dependencies {
        hash.update(dependency.output_hash.as_bytes());
    }
    Ok(hex(&hash.finalize()))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub probability: Option<f32>,
    pub speaker: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSpan {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub speaker: Option<String>,
    #[serde(default)]
    pub words: Vec<TranscriptWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptResult {
    pub language: Option<String>,
    #[serde(default)]
    pub spans: Vec<TranscriptSpan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShotBoundary {
    pub time: f64,
    pub score: f64,
}

pub fn parse_ffmpeg_scene_scores(stderr: &str) -> Vec<ShotBoundary> {
    let mut result = Vec::new();
    let mut pending_time = None;
    for line in stderr.lines() {
        if let Some(time) = token_number(line, "pts_time:") {
            pending_time = Some(time);
        }
        if let Some(score) =
            token_number(line, "lavfi.scene_score=").or_else(|| token_number(line, "scene_score="))
        {
            if let Some(time) = pending_time.take() {
                result.push(ShotBoundary { time, score });
            }
        }
    }
    result
}

fn token_number(line: &str, marker: &str) -> Option<f64> {
    let tail = line.split_once(marker)?.1;
    let token: String = tail
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        .collect();
    token.parse().ok()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioWindow {
    pub start: f64,
    pub end: f64,
    pub rms: f32,
    pub peak: f32,
    pub db: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SilenceRange {
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioFeatures {
    #[serde(default)]
    pub windows: Vec<AudioWindow>,
    #[serde(default)]
    pub silences: Vec<SilenceRange>,
}

pub fn analyze_pcm(
    samples: &[f32],
    sample_rate: u32,
    window_ms: u32,
    silence_db: f32,
    minimum_silence_ms: u32,
) -> AudioFeatures {
    if samples.is_empty() || sample_rate == 0 {
        return AudioFeatures::default();
    }
    let window_samples = ((sample_rate as u64 * window_ms.max(1) as u64) / 1000).max(1) as usize;
    let windows: Vec<_> = samples
        .chunks(window_samples)
        .enumerate()
        .map(|(i, chunk)| {
            let start = i * window_samples;
            // Decode boundaries are untrusted. A single non-finite or wildly
            // out-of-range value must not poison persisted JSON with nulls.
            let sanitized = chunk.iter().map(|value| {
                if value.is_finite() {
                    value.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            });
            let values = sanitized.collect::<Vec<_>>();
            let mean_square = values
                .iter()
                .map(|value| f64::from(*value) * f64::from(*value))
                .sum::<f64>()
                / values.len() as f64;
            let rms = mean_square.sqrt() as f32;
            let peak = values.iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
            let db = if rms > 0.0 {
                20.0 * rms.log10()
            } else {
                -120.0
            };
            AudioWindow {
                start: start as f64 / sample_rate as f64,
                end: (start + chunk.len()) as f64 / sample_rate as f64,
                rms,
                peak,
                db,
            }
        })
        .collect();
    let mut silences = Vec::new();
    let mut silence_start = None;
    for (index, window) in windows.iter().enumerate() {
        if window.db < silence_db {
            silence_start.get_or_insert(window.start);
        }
        let closes = window.db >= silence_db || index + 1 == windows.len();
        if closes {
            if let Some(start) = silence_start.take() {
                let end = if window.db >= silence_db {
                    window.start
                } else {
                    window.end
                };
                if (end - start) * 1000.0 >= minimum_silence_ms as f64 {
                    silences.push(SilenceRange { start, end });
                }
            }
        }
    }
    AudioFeatures { windows, silences }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryReason {
    SentenceEnd,
    SpeakerChange,
    Silence,
    ShotChange,
    EnergyChange,
    MaximumDuration,
    MediaEnd,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticSegment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(default)]
    pub reasons: Vec<BoundaryReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HighlightWeights {
    pub text: f32,
    pub audio: f32,
    pub quality: f32,
    pub penalties: f32,
}

impl Default for HighlightWeights {
    fn default() -> Self {
        Self {
            text: 0.5,
            audio: 0.25,
            quality: 0.25,
            penalties: 0.35,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HighlightConfig {
    pub maximum_candidates: usize,
    pub minimum_score: f32,
    pub duplicate_similarity: f32,
    pub weights: HighlightWeights,
}

impl Default for HighlightConfig {
    fn default() -> Self {
        Self {
            maximum_candidates: 20,
            minimum_score: 0.25,
            duplicate_similarity: 0.82,
            weights: HighlightWeights::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum HighlightReviewStatus {
    #[default]
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HighlightCandidate {
    pub id: String,
    pub asset_id: String,
    pub source_path: PathBuf,
    pub start: f64,
    pub end: f64,
    pub transcript: String,
    pub total_score: f32,
    pub text_score: f32,
    pub audio_score: f32,
    pub quality_score: f32,
    pub confidence: f32,
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub penalties: Vec<String>,
    #[serde(default)]
    pub review_status: HighlightReviewStatus,
}

pub fn semantic_segments(
    transcript: &TranscriptResult,
    shots: &[ShotBoundary],
    audio: &AudioFeatures,
    config: &AnalysisConfig,
    duration: f64,
) -> Vec<SemanticSegment> {
    let words: Vec<_> = transcript
        .spans
        .iter()
        .flat_map(|s| s.words.iter().map(move |w| (w, s.speaker.as_ref())))
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut boundaries: Vec<(f64, i32, BoundaryReason)> = Vec::new();
    for pair in words.windows(2) {
        let (word, speaker) = pair[0];
        let (next, next_speaker) = pair[1];
        if word.text.trim_end().ends_with(['.', '!', '?']) {
            boundaries.push((word.end, 100, BoundaryReason::SentenceEnd));
        }
        if speaker != next_speaker {
            boundaries.push((word.end, 90, BoundaryReason::SpeakerChange));
        }
        if next.start - word.end >= 0.5 {
            boundaries.push((word.end, 80, BoundaryReason::Silence));
        }
    }
    boundaries.extend(
        audio
            .silences
            .iter()
            .map(|s| ((s.start + s.end) / 2.0, 80, BoundaryReason::Silence)),
    );
    boundaries.extend(
        shots
            .iter()
            .map(|s| (s.time, 60, BoundaryReason::ShotChange)),
    );
    for pair in audio.windows.windows(2) {
        if (pair[1].db - pair[0].db).abs() >= 8.0 {
            boundaries.push((pair[1].start, 50, BoundaryReason::EnergyChange));
        }
    }
    let margin = config.segment_margin_ms as f64 / 1000.0;
    let mut result = Vec::new();
    let mut start_index = 0;
    while start_index < words.len() {
        let segment_start = words[start_index].0.start;
        let min_end = segment_start + config.minimum_segment_seconds;
        let max_end = (segment_start + config.maximum_segment_seconds)
            .min(duration.max(words.last().unwrap().0.end));
        let final_word_index = words
            .iter()
            .enumerate()
            .skip(start_index)
            .take_while(|(_, (w, _))| w.end <= max_end + 1e-6)
            .map(|(i, _)| i)
            .last()
            .unwrap_or(start_index);
        let mut selected = None;
        for (time, priority, reason) in &boundaries {
            if *time < min_end || *time > max_end {
                continue;
            }
            let split = words
                .iter()
                .enumerate()
                .skip(start_index)
                .take_while(|(_, (w, _))| w.end <= *time + 1e-6)
                .map(|(i, _)| i)
                .last();
            if let Some(index) = split {
                if index >= start_index
                    && selected.as_ref().is_none_or(|(_, p, _, _)| *priority > *p)
                {
                    selected = Some((index, *priority, reason.clone(), *time));
                }
            }
        }
        let (end_index, reason) = selected
            .map(|(i, _, r, _)| (i, r))
            .unwrap_or((final_word_index, BoundaryReason::MaximumDuration));
        let raw_end = words[end_index].0.end;
        let start = (segment_start - margin).max(
            result
                .last()
                .map(|s: &SemanticSegment| s.end)
                .unwrap_or(0.0),
        );
        let end = (raw_end + margin).min(duration.max(raw_end));
        let text = words[start_index..=end_index]
            .iter()
            .map(|(w, _)| w.text.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() && end > start {
            result.push(SemanticSegment {
                start,
                end,
                text,
                reasons: vec![reason],
            });
        }
        start_index = end_index + 1;
    }
    if let Some(last) = result.last_mut() {
        if last.end >= duration - margin {
            last.reasons.push(BoundaryReason::MediaEnd);
        }
    }
    result
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetResults {
    pub normalized_audio: Option<PathBuf>,
    pub transcript: Option<TranscriptResult>,
    pub shots: Option<Vec<ShotBoundary>>,
    pub audio: Option<AudioFeatures>,
    pub segments: Option<Vec<SemanticSegment>>,
    #[serde(default)]
    pub highlights: Option<Vec<HighlightCandidate>>,
}

impl Default for AssetResults {
    fn default() -> Self {
        Self {
            normalized_audio: None,
            transcript: None,
            shots: None,
            audio: None,
            segments: None,
            highlights: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetAnalysis {
    pub asset: MediaAssetSnapshot,
    pub fingerprint: Option<AssetFingerprint>,
    pub stage: AnalysisStage,
    pub progress: f32,
    pub attempts: u32,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    #[serde(default)]
    pub stages: BTreeMap<AnalysisStage, StageRecord>,
    pub results: AssetResults,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisJob {
    pub schema_version: u32,
    pub id: Uuid,
    pub folder_id: String,
    pub folder_name: String,
    #[serde(default)]
    pub source_selection: Option<AnalysisSourceSelection>,
    #[serde(default)]
    pub timeline_id: String,
    #[serde(default)]
    pub timeline_name: String,
    #[serde(default)]
    pub timeline_frame_rate: Option<f64>,
    pub include_subfolders: bool,
    pub config: AnalysisConfig,
    #[serde(default)]
    pub highlight_config: HighlightConfig,
    #[serde(default)]
    pub archetype_selection: Option<ArchetypeSelection>,
    #[serde(default)]
    pub sequence_plan: Option<SequencePlan>,
    #[serde(default)]
    pub timeline_writes: Vec<TimelineWriteRecord>,
    pub stage: AnalysisStage,
    pub progress: f32,
    pub attempts: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub cancel_requested: bool,
    #[serde(default)]
    pub health: AnalysisHealth,
    #[serde(default = "legacy_analysis_job_is_saved")]
    pub is_saved: bool,
    #[serde(default)]
    pub saved_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub assets: Vec<AssetAnalysis>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineWriteRecord {
    pub preflight_token: String,
    pub timeline_id: String,
    pub timeline_name: String,
    pub mode: String,
    pub sequence_revision: u32,
    pub appended_items: usize,
    pub marker_count: usize,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisSourceSelection {
    pub folder_id: String,
    pub folder_name: String,
    pub include_subfolders: bool,
    #[serde(default)]
    pub asset_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisHealth {
    #[default]
    Healthy,
    Repairing,
    RepairRequired,
    Failed,
}

fn legacy_analysis_job_is_saved() -> bool {
    true
}

impl AnalysisJob {
    pub fn new(
        folder_id: String,
        folder_name: String,
        timeline_id: String,
        timeline_name: String,
        include_subfolders: bool,
        config: AnalysisConfig,
        assets: Vec<MediaAssetSnapshot>,
    ) -> Self {
        let now = Utc::now();
        Self {
            schema_version: SCHEMA_VERSION,
            id: Uuid::new_v4(),
            folder_id: folder_id.clone(),
            folder_name: folder_name.clone(),
            source_selection: Some(AnalysisSourceSelection {
                folder_id: folder_id.clone(),
                folder_name: folder_name.clone(),
                include_subfolders,
                asset_ids: assets.iter().map(|asset| asset.id.clone()).collect(),
            }),
            timeline_id,
            timeline_name,
            timeline_frame_rate: None,
            include_subfolders,
            config,
            highlight_config: HighlightConfig::default(),
            archetype_selection: None,
            sequence_plan: None,
            timeline_writes: Vec::new(),
            stage: AnalysisStage::Discovered,
            progress: 0.0,
            attempts: 0,
            created_at: now,
            updated_at: now,
            completed_at: None,
            cancel_requested: false,
            health: AnalysisHealth::Healthy,
            is_saved: false,
            saved_at: None,
            assets: assets
                .into_iter()
                .map(|asset| AssetAnalysis {
                    asset,
                    fingerprint: None,
                    stage: AnalysisStage::Discovered,
                    progress: 0.0,
                    attempts: 0,
                    error_code: None,
                    error_detail: None,
                    stages: BTreeMap::new(),
                    results: AssetResults::default(),
                })
                .collect(),
        }
    }

    pub fn transition(&mut self, next: AnalysisStage) -> Result<(), AnalysisError> {
        if !self.stage.can_transition_to(next) {
            return Err(AnalysisError::IllegalTransition {
                from: self.stage,
                to: next,
            });
        }
        self.stage = next;
        self.updated_at = Utc::now();
        if matches!(
            next,
            AnalysisStage::ReadyForReview | AnalysisStage::Failed | AnalysisStage::Cancelled
        ) {
            self.completed_at = Some(self.updated_at);
        }
        Ok(())
    }


    pub fn upgrade_to_current_schema(&mut self) -> bool {
        let mut changed = false;
        if self.schema_version < SCHEMA_VERSION {
            self.schema_version = SCHEMA_VERSION;
            changed = true;
        }
        if self.source_selection.is_none() {
            self.source_selection = Some(AnalysisSourceSelection {
                folder_id: self.folder_id.clone(),
                folder_name: self.folder_name.clone(),
                include_subfolders: self.include_subfolders,
                asset_ids: self.assets.iter().map(|asset| asset.asset.id.clone()).collect(),
            });
            changed = true;
        }
        changed
    }

    pub fn validate_finite_numbers(&self) -> Result<(), AnalysisError> {
        let invalid = !self.progress.is_finite()
            || self.assets.iter().any(|asset| {
                !asset.progress.is_finite()
                    || !asset.asset.duration_seconds.is_finite()
                    || asset.asset.frame_rate.is_some_and(|rate| !rate.is_finite())
                    || asset.results.audio.as_ref().is_some_and(|audio| {
                        audio.windows.iter().any(|window| {
                            !window.start.is_finite()
                                || !window.end.is_finite()
                                || !window.rms.is_finite()
                                || !window.peak.is_finite()
                                || !window.db.is_finite()
                        })
                    })
                    || asset.results.highlights.as_ref().is_some_and(|highlights| {
                        highlights.iter().any(|candidate| {
                            !candidate.start.is_finite()
                                || !candidate.end.is_finite()
                                || !candidate.total_score.is_finite()
                                || !candidate.text_score.is_finite()
                                || !candidate.audio_score.is_finite()
                                || !candidate.quality_score.is_finite()
                                || !candidate.confidence.is_finite()
                        })
                    })
            })
            || self.sequence_plan.as_ref().is_some_and(|plan| {
                !plan.target_duration_seconds.is_finite()
                    || !plan.total_duration_seconds.is_finite()
                    || plan.items.iter().any(|item| {
                        !item.start.is_finite()
                            || !item.end.is_finite()
                            || !item.score.is_finite()
                    })
            });
        if invalid {
            return Err(AnalysisError::typed(
                "analysis_non_finite_number",
                Some(self.id.to_string()),
                true,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisEvent {
    pub job_id: Uuid,
    pub asset_id: Option<String>,
    pub stage: AnalysisStage,
    pub progress: f32,
    pub kind: EventKind,
    pub code: String,
    pub technical_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Transition,
    Progress,
    Warning,
    Failure,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct AnalysisStore {
    jobs_dir: PathBuf,
    assets_dir: PathBuf,
    backups_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisLoadWarning {
    pub path: PathBuf,
    pub detail: String,
}

impl AnalysisStore {
    pub fn new(
        app_data_dir: impl AsRef<Path>,
        app_cache_dir: impl AsRef<Path>,
    ) -> Result<Self, AnalysisError> {
        let jobs_dir = app_data_dir.as_ref().join("analysis/v1/jobs");
        let assets_dir = app_cache_dir.as_ref().join("analysis/v1/assets");
        let backups_dir = app_data_dir.as_ref().join("analysis/v1/backups");
        fs::create_dir_all(&jobs_dir)?;
        fs::create_dir_all(&assets_dir)?;
        fs::create_dir_all(&backups_dir)?;
        Ok(Self {
            jobs_dir,
            assets_dir,
            backups_dir,
        })
    }
    pub fn jobs_dir(&self) -> &Path {
        &self.jobs_dir
    }
    pub fn asset_dir(&self, fingerprint: &AssetFingerprint) -> Result<PathBuf, AnalysisError> {
        let path = self.assets_dir.join(&fingerprint.digest);
        fs::create_dir_all(&path)?;
        Ok(path)
    }
    pub fn save_job(&self, job: &AnalysisJob) -> Result<(), AnalysisError> {
        job.validate_finite_numbers()?;
        atomic_json(&self.jobs_dir.join(format!("{}.json", job.id)), job)
    }
    pub fn save_job_verified(&self, job: &AnalysisJob) -> Result<AnalysisJob, AnalysisError> {
        self.save_job(job)?;
        let verified = self.load_job(job.id)?;
        if verified != *job {
            return Err(AnalysisError::typed(
                "analysis_save_verification_failed",
                None,
                true,
            ));
        }
        Ok(verified)
    }
    pub fn load_job(&self, id: Uuid) -> Result<AnalysisJob, AnalysisError> {
        Ok(serde_json::from_reader(File::open(
            self.jobs_dir.join(format!("{id}.json")),
        )?)?)
    }
    pub fn list_jobs(&self) -> Result<Vec<AnalysisJob>, AnalysisError> {
        Ok(self.list_jobs_with_warnings()?.0)
    }

    /// Repairs the legacy corruption caused by transporting raw PCM through
    /// tauri-plugin-shell's line-oriented stdout collector. serde_json encoded
    /// the resulting NaN/Infinity values as null, so typed loading fails before
    /// the normal worker can invalidate the stage. Back up first, then retain
    /// valid preprocessing/transcription/shot data and queue audio+derivatives.
    pub fn repair_non_finite_audio_jobs(&self) -> Result<Vec<PathBuf>, AnalysisError> {
        let mut repaired = Vec::new();
        for entry in fs::read_dir(&self.jobs_dir)? {
            let path = entry?.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let mut value: serde_json::Value = serde_json::from_reader(File::open(&path)?)?;
            let Some(assets) = value.get_mut("assets").and_then(|value| value.as_array_mut()) else {
                continue;
            };
            let mut affected = false;
            for asset in assets {
                let invalid_audio = asset
                    .pointer("/results/audio/windows")
                    .and_then(|value| value.as_array())
                    .is_some_and(|windows| windows.iter().any(|window| {
                        ["rms", "peak", "db"]
                            .iter()
                            .any(|field| window.get(field).is_some_and(serde_json::Value::is_null))
                    }));
                if !invalid_audio {
                    continue;
                }
                affected = true;
                if let Some(results) = asset.get_mut("results").and_then(|value| value.as_object_mut()) {
                    results.insert("audio".into(), serde_json::Value::Null);
                    results.insert("segments".into(), serde_json::Value::Null);
                    results.insert("highlights".into(), serde_json::Value::Null);
                }
                if let Some(stages) = asset.get_mut("stages").and_then(|value| value.as_object_mut()) {
                    for stage in ["AUDIO_ANALYSIS", "SEMANTIC_SEGMENTATION", "HIGHLIGHT_SCORING"] {
                        stages.remove(stage);
                    }
                }
                if let Some(object) = asset.as_object_mut() {
                    object.insert("stage".into(), serde_json::Value::String("QUEUED".into()));
                    object.insert("progress".into(), serde_json::json!(0.0));
                    object.insert("errorCode".into(), serde_json::Value::Null);
                    object.insert("errorDetail".into(), serde_json::Value::Null);
                }
            }
            if !affected {
                continue;
            }

            let backup = self.backups_dir.join(format!(
                "{}-pre-finite-audio-{}.json",
                path.file_stem().unwrap_or_default().to_string_lossy(),
                Utc::now().timestamp_millis()
            ));
            fs::copy(&path, &backup)?;
            if let Some(object) = value.as_object_mut() {
                object.insert("schemaVersion".into(), serde_json::json!(SCHEMA_VERSION));
                object.insert("stage".into(), serde_json::Value::String("QUEUED".into()));
                object.insert("progress".into(), serde_json::json!(0.0));
                object.insert("completedAt".into(), serde_json::Value::Null);
                object.insert("cancelRequested".into(), serde_json::Value::Bool(false));
                object.insert("health".into(), serde_json::Value::String("repairing".into()));
                object.insert("sequencePlan".into(), serde_json::Value::Null);
                object.insert("updatedAt".into(), serde_json::json!(Utc::now()));
            }
            atomic_json(&path, &value)?;
            repaired.push(backup);
        }
        Ok(repaired)
    }
    pub fn list_jobs_with_warnings(
        &self,
    ) -> Result<(Vec<AnalysisJob>, Vec<AnalysisLoadWarning>), AnalysisError> {
        let mut jobs = Vec::new();
        let mut warnings = Vec::new();
        for entry in fs::read_dir(&self.jobs_dir)? {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(error) => {
                    warnings.push(AnalysisLoadWarning {
                        path: self.jobs_dir.clone(),
                        detail: error.to_string(),
                    });
                    continue;
                }
            };
            if path.extension().is_some_and(|e| e == "json") {
                match File::open(&path) {
                    Ok(file) => match serde_json::from_reader(file) {
                        Ok(job) => jobs.push(job),
                        Err(error) => warnings.push(AnalysisLoadWarning {
                            path,
                            detail: error.to_string(),
                        }),
                    },
                    Err(error) => warnings.push(AnalysisLoadWarning {
                        path,
                        detail: error.to_string(),
                    }),
                }
            }
        }
        jobs.sort_by_key(|job: &AnalysisJob| std::cmp::Reverse(job.created_at));
        Ok((jobs, warnings))
    }
    pub fn delete_job(&self, id: Uuid) -> Result<(), AnalysisError> {
        let path = self.jobs_dir.join(format!("{id}.json"));
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
    pub fn save_artifact<T: Serialize>(
        &self,
        fingerprint: &AssetFingerprint,
        name: &str,
        value: &T,
    ) -> Result<PathBuf, AnalysisError> {
        let path = self.asset_dir(fingerprint)?.join(format!("{name}.json"));
        atomic_json(&path, value)?;
        Ok(path)
    }
    pub fn load_artifact<T: for<'de> Deserialize<'de>>(
        &self,
        fingerprint: &AssetFingerprint,
        name: &str,
    ) -> Result<T, AnalysisError> {
        Ok(serde_json::from_reader(File::open(
            self.asset_dir(fingerprint)?.join(format!("{name}.json")),
        )?)?)
    }
}

fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<(), AnalysisError> {
    let parent = path
        .parent()
        .ok_or_else(|| AnalysisError::typed("analysis_invalid_storage_path", None, false))?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        Uuid::new_v4()
    ));
    {
        let mut file = File::create(&temp)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    replace_file(&temp, path)?;
    Ok(())
}

#[cfg(windows)]
fn replace_file(temp: &Path, path: &Path) -> Result<(), AnalysisError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(temp: &Path, path: &Path) -> Result<(), AnalysisError> {
    fs::rename(temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn state_machine_accepts_pipeline_and_rejects_skips() {
        let mut job = AnalysisJob::new(
            "f".into(),
            "folder".into(),
            "t".into(),
            "timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        for stage in [
            AnalysisStage::Queued,
            AnalysisStage::Preprocessing,
            AnalysisStage::Transcribing,
            AnalysisStage::ShotDetection,
            AnalysisStage::AudioAnalysis,
            AnalysisStage::SemanticSegmentation,
            AnalysisStage::HighlightScoring,
            AnalysisStage::ReadyForReview,
        ] {
            job.transition(stage).unwrap();
        }
        assert!(job.transition(AnalysisStage::Queued).is_err());
    }

    #[test]
    fn cancellation_and_retry_are_recoverable() {
        let mut job = AnalysisJob::new(
            "f".into(),
            "folder".into(),
            "t".into(),
            "timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        job.transition(AnalysisStage::Queued).unwrap();
        job.transition(AnalysisStage::Cancelled).unwrap();
        job.transition(AnalysisStage::Queued).unwrap();
    }

    #[test]
    fn audio_features_find_half_second_silence() {
        let mut samples = vec![0.5; 1000];
        samples.extend(vec![0.0; 500]);
        samples.extend(vec![0.5; 500]);
        let result = analyze_pcm(&samples, 1000, 100, -40.0, 500);
        assert_eq!(result.windows.len(), 20);
        assert_eq!(
            result.silences,
            vec![SilenceRange {
                start: 1.0,
                end: 1.5
            }]
        );
    }

    #[test]
    fn audio_features_sanitize_non_finite_and_out_of_range_samples() {
        let result = analyze_pcm(
            &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 4.0, -4.0, 0.5],
            6,
            1_000,
            -40.0,
            100,
        );
        assert_eq!(result.windows.len(), 1);
        let window = &result.windows[0];
        assert!(window.rms.is_finite());
        assert!(window.peak.is_finite());
        assert!(window.db.is_finite());
        assert!(window.peak <= 1.0);
    }

    #[test]
    fn parses_ffmpeg_metadata_lines() {
        let log = "[Parsed_metadata] frame:1 pts:10 pts_time:0.4\n[Parsed_metadata] lavfi.scene_score=0.421";
        assert_eq!(
            parse_ffmpeg_scene_scores(log),
            vec![ShotBoundary {
                time: 0.4,
                score: 0.421
            }]
        );
    }

    #[cfg(windows)]
    #[test]
    fn packaged_ffmpeg_scene_filter_parses_generated_video() {
        let ffmpeg = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../binaries/ffmpeg-x86_64-pc-windows-msvc.exe");
        if !ffmpeg.is_file() {
            eprintln!("packaged FFmpeg is not prepared; integration check skipped");
            return;
        }
        let output = std::process::Command::new(ffmpeg)
            .args([
                "-nostdin",
                "-hide_banner",
                "-f",
                "lavfi",
                "-i",
                "color=red:d=1:s=64x64:r=10",
                "-f",
                "lavfi",
                "-i",
                "color=blue:d=1:s=64x64:r=10",
                "-filter_complex",
                "[0:v][1:v]concat=n=2:v=1:a=0,select=gt(scene\\,0.1),metadata=print",
                "-f",
                "null",
                "-",
            ])
            .output()
            .expect("run packaged FFmpeg");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let boundaries = parse_ffmpeg_scene_scores(&String::from_utf8_lossy(&output.stderr));
        assert!(
            boundaries
                .iter()
                .any(|boundary| (0.8..=1.2).contains(&boundary.time))
        );
    }

    #[test]
    fn persistence_round_trip_and_atomic_replace() {
        let root = std::env::temp_dir().join(format!("analysis-engine-test-{}", Uuid::new_v4()));
        let store = AnalysisStore::new(root.join("data"), root.join("cache")).unwrap();
        let mut job = AnalysisJob::new(
            "f".into(),
            "folder".into(),
            "t".into(),
            "timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        let verified = store.save_job_verified(&job).unwrap();
        assert_eq!(verified, job);
        job.attempts = 2;
        let verified = store.save_job_verified(&job).unwrap();
        assert_eq!(verified, job);
        assert_eq!(store.load_job(job.id).unwrap().attempts, 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn persistence_rejects_non_finite_numbers_before_writing() {
        let root = std::env::temp_dir().join(format!("analysis-engine-test-{}", Uuid::new_v4()));
        let store = AnalysisStore::new(root.join("data"), root.join("cache")).unwrap();
        let mut job = AnalysisJob::new(
            "f".into(),
            "folder".into(),
            "".into(),
            "".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        job.progress = f32::NAN;
        let error = store.save_job(&job).unwrap_err();
        assert_eq!(error.code(), "analysis_non_finite_number");
        assert!(!store.jobs_dir().join(format!("{}.json", job.id)).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn corrupted_audio_json_is_backed_up_and_queued_for_repair() {
        let root = std::env::temp_dir().join(format!("analysis-repair-test-{}", Uuid::new_v4()));
        let store = AnalysisStore::new(root.join("data"), root.join("cache")).unwrap();
        let asset = MediaAssetSnapshot {
            id: "asset-1".into(),
            resolve_id: "resolve-1".into(),
            name: "clip.mov".into(),
            path: root.join("clip.mov"),
            folder_id: "folder".into(),
            folder_path: "/folder".into(),
            kind: MediaKind::Video,
            online: true,
            duration_seconds: 10.0,
            frame_rate: Some(30.0),
            properties: BTreeMap::new(),
        };
        let job = AnalysisJob::new(
            "folder".into(),
            "Folder".into(),
            "".into(),
            "".into(),
            false,
            AnalysisConfig::default(),
            vec![asset],
        );
        let mut value = serde_json::to_value(&job).unwrap();
        value["stage"] = serde_json::json!("READY_FOR_REVIEW");
        value["assets"][0]["stage"] = serde_json::json!("READY_FOR_REVIEW");
        value["assets"][0]["results"]["audio"] = serde_json::json!({
            "windows": [{ "start": 0.0, "end": 0.1, "rms": null, "peak": 1.0, "db": null }],
            "silences": []
        });
        value["assets"][0]["results"]["segments"] = serde_json::json!([]);
        value["assets"][0]["results"]["highlights"] = serde_json::json!([]);
        value["assets"][0]["stages"] = serde_json::json!({
            "AUDIO_ANALYSIS": {},
            "SEMANTIC_SEGMENTATION": {},
            "HIGHLIGHT_SCORING": {}
        });
        fs::write(
            store.jobs_dir().join(format!("{}.json", job.id)),
            serde_json::to_vec_pretty(&value).unwrap(),
        )
        .unwrap();

        let backups = store.repair_non_finite_audio_jobs().unwrap();
        assert_eq!(backups.len(), 1);
        assert!(backups[0].is_file());
        let repaired = store.load_job(job.id).unwrap();
        assert_eq!(repaired.schema_version, SCHEMA_VERSION);
        assert_eq!(repaired.health, AnalysisHealth::Repairing);
        assert_eq!(repaired.stage, AnalysisStage::Queued);
        assert!(repaired.assets[0].results.audio.is_none());
        assert!(repaired.assets[0].results.segments.is_none());
        assert!(repaired.assets[0].results.highlights.is_none());
        assert!(!repaired.assets[0].stages.contains_key(&AnalysisStage::AudioAnalysis));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_jobs_are_retained_as_saved() {
        let job = AnalysisJob::new(
            "f".into(),
            "folder".into(),
            "t".into(),
            "timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        assert!(!job.is_saved);

        let mut value = serde_json::to_value(&job).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("isSaved");
        object.remove("savedAt");
        object.remove("archetypeSelection");
        object.remove("sequencePlan");
        object.remove("sourceSelection");
        object.remove("health");
        object.insert("schemaVersion".into(), serde_json::json!(1));
        let restored: AnalysisJob = serde_json::from_value(value).unwrap();

        assert!(restored.is_saved);
        assert!(restored.saved_at.is_none());
        assert!(restored.archetype_selection.is_none());
        assert!(restored.sequence_plan.is_none());
        assert!(restored.source_selection.is_none());
        assert_eq!(restored.health, AnalysisHealth::Healthy);
    }

    #[test]
    fn corrupt_jobs_are_reported_without_hiding_valid_jobs() {
        let root = std::env::temp_dir().join(format!("analysis-engine-test-{}", Uuid::new_v4()));
        let store = AnalysisStore::new(root.join("data"), root.join("cache")).unwrap();
        let job = AnalysisJob::new(
            "f".into(),
            "folder".into(),
            "t".into(),
            "timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        store.save_job(&job).unwrap();
        fs::write(store.jobs_dir().join("corrupt.json"), b"not-json").unwrap();

        let (jobs, warnings) = store.list_jobs_with_warnings().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].path.ends_with("corrupt.json"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fingerprint_changes_with_file_contents() {
        let root = std::env::temp_dir().join(format!("analysis-fingerprint-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let file = root.join("sample.bin");
        fs::write(&file, b"first").unwrap();
        let a = fingerprint(&file, 2.0).unwrap();
        std::thread::sleep(Duration::from_millis(2));
        fs::write(&file, b"second").unwrap();
        let b = fingerprint(&file, 2.0).unwrap();
        assert_ne!(a.digest, b.digest);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage_hash_invalidates_config_and_dependencies() {
        let fingerprint = AssetFingerprint {
            schema_version: 1,
            canonical_path: "C:\\clip.wav".into(),
            size_bytes: 4,
            modified_unix_ms: 1,
            duration_millis: 1000,
            partial_sha256: "partial".into(),
            digest: "asset".into(),
        };
        let dependency = StageRecord {
            analyzer_version: "1".into(),
            input_hash: "in".into(),
            output_hash: "out-a".into(),
            completed_at: Utc::now(),
            duration_ms: 1,
            warnings: vec![],
        };
        let base = stage_input_hash(
            &fingerprint,
            &serde_json::json!({"threshold":0.35}),
            "stage-v1",
            &[&dependency],
        )
        .unwrap();
        let config_changed = stage_input_hash(
            &fingerprint,
            &serde_json::json!({"threshold":0.5}),
            "stage-v1",
            &[&dependency],
        )
        .unwrap();
        let mut dependency_changed = dependency.clone();
        dependency_changed.output_hash = "out-b".into();
        let dependency_changed = stage_input_hash(
            &fingerprint,
            &serde_json::json!({"threshold":0.35}),
            "stage-v1",
            &[&dependency_changed],
        )
        .unwrap();
        assert_ne!(base, config_changed);
        assert_ne!(base, dependency_changed);
    }

    #[test]
    fn segmentation_uses_whole_words_without_overlap() {
        let words = (0..12)
            .map(|i| TranscriptWord {
                text: if i == 5 {
                    "six.".into()
                } else {
                    format!("w{i}")
                },
                start: i as f64,
                end: i as f64 + 0.8,
                probability: None,
                speaker: None,
            })
            .collect();
        let transcript = TranscriptResult {
            language: Some("en".into()),
            spans: vec![TranscriptSpan {
                text: "".into(),
                start: 0.0,
                end: 11.8,
                speaker: None,
                words,
            }],
        };
        let result = semantic_segments(
            &transcript,
            &[],
            &AudioFeatures::default(),
            &AnalysisConfig::default(),
            12.0,
        );
        assert!(result.len() >= 2);
        assert!(result.windows(2).all(|s| s[0].end <= s[1].start));
        assert!(result.iter().all(|s| !s.text.is_empty()));
    }
}
