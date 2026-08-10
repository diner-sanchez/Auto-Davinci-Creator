use analysis_engine::{
    AssetAnalysis, AudioFeatures, HighlightCandidate, HighlightConfig, HighlightReviewStatus,
    SemanticSegment, TranscriptResult,
};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub const SCORER_VERSION: &str = "basic-highlight-v1";

pub fn score_asset(
    asset: &AssetAnalysis,
    config: &HighlightConfig,
    previous: &[HighlightCandidate],
) -> Vec<HighlightCandidate> {
    let Some(segments) = asset.results.segments.as_deref() else {
        return Vec::new();
    };
    let transcript = asset.results.transcript.as_ref();
    let audio = asset.results.audio.as_ref();
    let previous_reviews: HashMap<_, _> = previous
        .iter()
        .map(|candidate| (candidate.id.as_str(), candidate.review_status))
        .collect();

    let mut candidates: Vec<_> = segments
        .iter()
        .filter_map(|segment| {
            score_segment(asset, segment, transcript, audio, config, &previous_reviews)
        })
        .collect();
    rank_and_deduplicate(&mut candidates, config);
    candidates
}

pub fn rank_and_deduplicate(candidates: &mut Vec<HighlightCandidate>, config: &HighlightConfig) {
    candidates.sort_by(compare_candidates);
    deduplicate(candidates, config.duplicate_similarity.clamp(0.0, 1.0));
    candidates.truncate(config.maximum_candidates);
}

fn score_segment(
    asset: &AssetAnalysis,
    segment: &SemanticSegment,
    transcript: Option<&TranscriptResult>,
    audio: Option<&AudioFeatures>,
    config: &HighlightConfig,
    previous_reviews: &HashMap<&str, HighlightReviewStatus>,
) -> Option<HighlightCandidate> {
    let text = segment.text.trim();
    let duration = segment.end - segment.start;
    if text.is_empty() || duration <= 0.0 {
        return None;
    }
    let tokens = tokens(text);
    if tokens.is_empty() {
        return None;
    }

    let confidence = transcript_confidence(transcript, segment.start, segment.end);
    let complete = text.ends_with(['.', '!', '?', '¡', '¿']);
    let useful_length = triangular(tokens.len() as f32, 5.0, 18.0, 55.0);
    let concrete = text.chars().any(|character| character.is_ascii_digit());
    let call_to_action = contains_phrase(
        &tokens,
        &[
            "vote",
            "vota",
            "voten",
            "join",
            "unete",
            "participa",
            "acompananos",
            "support",
            "apoya",
            "defend",
            "defiende",
            "together",
            "juntos",
        ],
    );
    let emphatic = text.ends_with('!');
    let text_score = (useful_length * 0.4
        + confidence * 0.25
        + if complete { 0.2 } else { 0.0 }
        + if concrete || call_to_action || emphatic {
            0.15
        } else {
            0.0
        })
    .clamp(0.0, 1.0);

    let audio_metrics = audio_metrics(audio, segment.start, segment.end);
    let audio_score = (audio_metrics.audible_ratio * 0.45
        + audio_metrics.loudness * 0.35
        + audio_metrics.dynamics * 0.2)
        .clamp(0.0, 1.0);
    let duration_quality = triangular(duration as f32, 3.0, 10.0, 30.0);
    let quality_score =
        (confidence * 0.45 + duration_quality * 0.35 + (1.0 - audio_metrics.clipped_ratio) * 0.2)
            .clamp(0.0, 1.0);

    let mut reasons = Vec::new();
    if complete {
        reasons.push("highlight_reason_complete_idea".into());
    }
    if concrete {
        reasons.push("highlight_reason_concrete_detail".into());
    }
    if call_to_action {
        reasons.push("highlight_reason_call_to_action".into());
    }
    if audio_score >= 0.65 {
        reasons.push("highlight_reason_strong_audio".into());
    }
    if confidence >= 0.8 {
        reasons.push("highlight_reason_clear_speech".into());
    }
    if !segment.reasons.is_empty() {
        reasons.push("highlight_reason_natural_boundary".into());
    }

    let mut penalties = Vec::new();
    let mut penalty_score = 0.0_f32;
    if duration < 4.0 {
        penalties.push("highlight_penalty_too_short".into());
        penalty_score += 0.25;
    }
    if duration > 25.0 {
        penalties.push("highlight_penalty_too_long".into());
        penalty_score += 0.15;
    }
    if !complete {
        penalties.push("highlight_penalty_incomplete".into());
        penalty_score += 0.18;
    }
    if confidence < 0.6 {
        penalties.push("highlight_penalty_low_confidence".into());
        penalty_score += 0.25;
    }
    if audio_metrics.silence_ratio > 0.25 {
        penalties.push("highlight_penalty_long_silence".into());
        penalty_score += audio_metrics.silence_ratio.min(0.5);
    }
    if audio_metrics.clipped_ratio > 0.1 {
        penalties.push("highlight_penalty_clipping".into());
        penalty_score += 0.2;
    }

    let weights = &config.weights;
    let positive_weight = (weights.text + weights.audio + weights.quality).max(f32::EPSILON);
    let positive =
        (text_score * weights.text + audio_score * weights.audio + quality_score * weights.quality)
            / positive_weight;
    let total_score = (positive - penalty_score * weights.penalties).clamp(0.0, 1.0);
    if total_score < config.minimum_score.clamp(0.0, 1.0) {
        return None;
    }

    let id = candidate_id(
        asset
            .fingerprint
            .as_ref()
            .map(|value| value.digest.as_str()),
        &asset.asset.id,
        segment.start,
        segment.end,
        text,
    );
    Some(HighlightCandidate {
        review_status: previous_reviews
            .get(id.as_str())
            .copied()
            .unwrap_or_default(),
        id,
        asset_id: asset.asset.id.clone(),
        source_path: asset.asset.path.clone(),
        start: segment.start,
        end: segment.end,
        transcript: text.into(),
        total_score,
        text_score,
        audio_score,
        quality_score,
        confidence,
        reasons,
        penalties,
    })
}

#[derive(Default)]
struct AudioMetrics {
    audible_ratio: f32,
    silence_ratio: f32,
    loudness: f32,
    dynamics: f32,
    clipped_ratio: f32,
}

fn audio_metrics(audio: Option<&AudioFeatures>, start: f64, end: f64) -> AudioMetrics {
    let Some(audio) = audio else {
        return AudioMetrics::default();
    };
    let windows: Vec<_> = audio
        .windows
        .iter()
        .filter(|window| window.end > start && window.start < end)
        .collect();
    if windows.is_empty() {
        return AudioMetrics::default();
    }
    let count = windows.len() as f32;
    let audible = windows.iter().filter(|window| window.db >= -40.0).count() as f32 / count;
    let mean_db = windows.iter().map(|window| window.db).sum::<f32>() / count;
    let min_db = windows
        .iter()
        .map(|window| window.db)
        .fold(f32::INFINITY, f32::min);
    let max_db = windows
        .iter()
        .map(|window| window.db)
        .fold(f32::NEG_INFINITY, f32::max);
    let clipped = windows.iter().filter(|window| window.peak >= 0.995).count() as f32 / count;
    let duration = (end - start).max(f64::EPSILON);
    let silent_duration: f64 = audio
        .silences
        .iter()
        .map(|silence| (silence.end.min(end) - silence.start.max(start)).max(0.0))
        .sum();
    AudioMetrics {
        audible_ratio: audible,
        silence_ratio: (silent_duration / duration).clamp(0.0, 1.0) as f32,
        loudness: ((mean_db + 45.0) / 30.0).clamp(0.0, 1.0),
        dynamics: ((max_db - min_db) / 18.0).clamp(0.0, 1.0),
        clipped_ratio: clipped,
    }
}

fn transcript_confidence(transcript: Option<&TranscriptResult>, start: f64, end: f64) -> f32 {
    let probabilities: Vec<_> = transcript
        .into_iter()
        .flat_map(|result| &result.spans)
        .flat_map(|span| &span.words)
        .filter(|word| word.end > start && word.start < end)
        .filter_map(|word| word.probability)
        .collect();
    if probabilities.is_empty() {
        0.65
    } else {
        (probabilities.iter().sum::<f32>() / probabilities.len() as f32).clamp(0.0, 1.0)
    }
}

fn triangular(value: f32, minimum: f32, ideal: f32, maximum: f32) -> f32 {
    if value <= minimum || value >= maximum {
        0.0
    } else if value <= ideal {
        (value - minimum) / (ideal - minimum)
    } else {
        (maximum - value) / (maximum - ideal)
    }
}

fn contains_phrase(tokens: &[String], phrases: &[&str]) -> bool {
    tokens.iter().any(|token| phrases.contains(&token.as_str()))
}

fn tokens(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn candidate_id(
    fingerprint: Option<&str>,
    asset_id: &str,
    start: f64,
    end: f64,
    text: &str,
) -> String {
    let mut hash = Sha256::new();
    hash.update(fingerprint.unwrap_or(asset_id).as_bytes());
    hash.update(start.to_le_bytes());
    hash.update(end.to_le_bytes());
    hash.update(text.as_bytes());
    format!("highlight-{:x}", hash.finalize())
}

fn compare_candidates(left: &HighlightCandidate, right: &HighlightCandidate) -> Ordering {
    right
        .total_score
        .partial_cmp(&left.total_score)
        .unwrap_or(Ordering::Equal)
        .then_with(|| {
            left.start
                .partial_cmp(&right.start)
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| left.id.cmp(&right.id))
}

fn deduplicate(candidates: &mut Vec<HighlightCandidate>, threshold: f32) {
    let mut kept: Vec<HighlightCandidate> = Vec::new();
    for candidate in candidates.drain(..) {
        let duplicate = kept.iter().any(|other| {
            let semantic = jaccard(&tokens(&candidate.transcript), &tokens(&other.transcript));
            let temporal = candidate.asset_id == other.asset_id
                && overlap_ratio(candidate.start, candidate.end, other.start, other.end) >= 0.8;
            semantic >= threshold || temporal
        });
        if !duplicate {
            kept.push(candidate);
        }
    }
    *candidates = kept;
}

fn jaccard(left: &[String], right: &[String]) -> f32 {
    let left: HashSet<_> = left.iter().collect();
    let right: HashSet<_> = right.iter().collect();
    let union = left.union(&right).count();
    if union == 0 {
        return 0.0;
    }
    left.intersection(&right).count() as f32 / union as f32
}

fn overlap_ratio(left_start: f64, left_end: f64, right_start: f64, right_end: f64) -> f64 {
    let intersection = (left_end.min(right_end) - left_start.max(right_start)).max(0.0);
    let shortest = (left_end - left_start)
        .min(right_end - right_start)
        .max(f64::EPSILON);
    intersection / shortest
}

#[cfg(test)]
mod tests {
    use super::*;
    use analysis_engine::{
        AnalysisConfig, AnalysisJob, AudioWindow, BoundaryReason, MediaAssetSnapshot, MediaKind,
        TranscriptSpan, TranscriptWord,
    };
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn asset() -> AssetAnalysis {
        let mut job = AnalysisJob::new(
            "folder".into(),
            "Folder".into(),
            "timeline".into(),
            "Timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![MediaAssetSnapshot {
                id: "asset-1".into(),
                resolve_id: "resolve-asset-1".into(),
                name: "speech.mp4".into(),
                path: PathBuf::from("C:/speech.mp4"),
                folder_id: "folder".into(),
                folder_path: "Root/Speeches".into(),
                duration_seconds: 40.0,
                frame_rate: Some(30.0),
                kind: MediaKind::Video,
                online: true,
                properties: BTreeMap::new(),
            }],
        );
        let asset = &mut job.assets[0];
        asset.results.segments = Some(vec![
            SemanticSegment {
                start: 0.0,
                end: 8.0,
                text: "Juntos vamos a construir una ciudad mejor para todos.".into(),
                reasons: vec![BoundaryReason::SentenceEnd],
            },
            SemanticSegment {
                start: 10.0,
                end: 18.0,
                text: "Juntos vamos a construir una ciudad mejor para todos.".into(),
                reasons: vec![BoundaryReason::SentenceEnd],
            },
        ]);
        asset.results.transcript = Some(TranscriptResult {
            language: Some("es".into()),
            spans: vec![TranscriptSpan {
                text: "Juntos vamos a construir una ciudad mejor para todos.".into(),
                start: 0.0,
                end: 8.0,
                speaker: None,
                words: (0..10)
                    .map(|index| TranscriptWord {
                        text: "palabra".into(),
                        start: index as f64 * 0.7,
                        end: index as f64 * 0.7 + 0.5,
                        probability: Some(0.95),
                        speaker: None,
                    })
                    .collect(),
            }],
        });
        asset.results.audio = Some(AudioFeatures {
            windows: (0..180)
                .map(|index| AudioWindow {
                    start: index as f64 / 10.0,
                    end: index as f64 / 10.0 + 0.1,
                    rms: 0.1,
                    peak: 0.4,
                    db: -20.0 + (index % 3) as f32,
                })
                .collect(),
            silences: Vec::new(),
        });
        job.assets.remove(0)
    }

    #[test]
    fn scores_explainable_candidate_and_removes_duplicate() {
        let candidates = score_asset(&asset(), &HighlightConfig::default(), &[]);
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].total_score > 0.5);
        assert!(
            candidates[0]
                .reasons
                .contains(&"highlight_reason_complete_idea".into())
        );
    }

    #[test]
    fn preserves_manual_review_when_rescoring() {
        let source = asset();
        let mut previous = score_asset(&source, &HighlightConfig::default(), &[]);
        previous[0].review_status = HighlightReviewStatus::Approved;
        let rescored = score_asset(&source, &HighlightConfig::default(), &previous);
        assert_eq!(rescored[0].review_status, HighlightReviewStatus::Approved);
    }

    #[test]
    fn weight_changes_do_not_require_analysis_inputs_to_change() {
        let source = asset();
        let initial = score_asset(&source, &HighlightConfig::default(), &[]);
        let mut config = HighlightConfig::default();
        config.weights.audio = 10.0;
        let rescored = score_asset(&source, &config, &initial);
        assert_eq!(initial[0].id, rescored[0].id);
        assert_ne!(initial[0].total_score, rescored[0].total_score);
    }

    #[test]
    fn removes_semantic_duplicates_across_assets() {
        let source = asset();
        let mut candidates = score_asset(&source, &HighlightConfig::default(), &[]);
        let mut duplicate = candidates[0].clone();
        duplicate.id.push_str("-other");
        duplicate.asset_id = "asset-2".into();
        duplicate.total_score -= 0.1;
        candidates.push(duplicate);
        rank_and_deduplicate(&mut candidates, &HighlightConfig::default());
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].asset_id, "asset-1");
    }
}
