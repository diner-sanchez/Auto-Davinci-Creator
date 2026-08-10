use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TimelineWriteMode {
    New,
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineClipInput {
    pub sequence_item_id: String,
    pub media_pool_item_id: String,
    pub source_name: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub source_frame_rate: f64,
    pub source_duration_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePreflightRequest {
    pub timeline_name: String,
    pub mode: TimelineWriteMode,
    #[serde(default)]
    pub source_timeline_id: Option<String>,
    pub timeline_frame_rate: f64,
    pub sequence_revision: u32,
    #[serde(default)]
    pub sequence_complete: bool,
    pub clips: Vec<TimelineClipInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedTimelineClip {
    pub order: usize,
    pub sequence_item_id: String,
    pub media_pool_item_id: String,
    pub source_name: String,
    pub start_frame: i64,
    pub end_frame: i64,
    pub record_frame: i64,
    pub duration_frames: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePreflight {
    pub token: String,
    pub timeline_name: String,
    pub mode: TimelineWriteMode,
    pub source_timeline_id: Option<String>,
    pub timeline_frame_rate: f64,
    pub sequence_revision: u32,
    pub sequence_complete: bool,
    pub total_frames: i64,
    pub clips: Vec<ResolvedTimelineClip>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TimelineWriteStatus {
    Completed,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineWriteReceipt {
    pub preflight_token: String,
    pub timeline_id: String,
    pub timeline_name: String,
    pub status: TimelineWriteStatus,
    pub appended_items: usize,
    pub expected_items: usize,
    #[serde(default)]
    pub marker_count: usize,
    #[serde(default)]
    pub clips: Vec<TimelineWrittenClip>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineWrittenClip {
    pub sequence_item_id: String,
    pub media_pool_item_id: String,
    pub timeline_item_id: String,
    pub start_frame: i64,
    pub end_frame: i64,
    pub record_frame: i64,
    pub marker_frame: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineError(&'static str);

impl TimelineError {
    pub fn code(&self) -> &'static str { self.0 }
}

fn finite_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

pub fn build_preflight(request: TimelinePreflightRequest) -> Result<TimelinePreflight, TimelineError> {
    let name = request.timeline_name.trim();
    if name.is_empty() { return Err(TimelineError("timeline_name_required")); }
    if !finite_positive(request.timeline_frame_rate) {
        return Err(TimelineError("timeline_frame_rate_invalid"));
    }
    if request.mode == TimelineWriteMode::Duplicate &&
        request.source_timeline_id.as_deref().is_none_or(|id| id.trim().is_empty()) {
        return Err(TimelineError("timeline_duplicate_source_required"));
    }
    if request.clips.is_empty() { return Err(TimelineError("timeline_sequence_empty")); }

    let mut record_frame = 0_i64;
    let mut clips = Vec::with_capacity(request.clips.len());
    for (order, clip) in request.clips.into_iter().enumerate() {
        if clip.sequence_item_id.trim().is_empty() || clip.media_pool_item_id.trim().is_empty() {
            return Err(TimelineError("timeline_media_reference_missing"));
        }
        if !clip.start_seconds.is_finite() || !clip.end_seconds.is_finite() ||
            clip.start_seconds < 0.0 || clip.end_seconds <= clip.start_seconds {
            return Err(TimelineError("timeline_source_range_invalid"));
        }
        if !finite_positive(clip.source_frame_rate) {
            return Err(TimelineError("timeline_source_frame_rate_invalid"));
        }
        if !finite_positive(clip.source_duration_seconds) ||
            clip.end_seconds > clip.source_duration_seconds + (0.5 / clip.source_frame_rate) {
            return Err(TimelineError("timeline_source_range_out_of_bounds"));
        }

        // Resolve's endFrame is inclusive. A half-open interval [start, end)
        // therefore maps to floor(start*fps)..ceil(end*fps)-1.
        let start_frame = (clip.start_seconds * clip.source_frame_rate).floor() as i64;
        let end_frame = (clip.end_seconds * clip.source_frame_rate).ceil() as i64 - 1;
        let source_frames = end_frame - start_frame + 1;
        let duration_seconds = source_frames as f64 / clip.source_frame_rate;
        let duration_frames = (duration_seconds * request.timeline_frame_rate).round().max(1.0) as i64;
        clips.push(ResolvedTimelineClip {
            order,
            sequence_item_id: clip.sequence_item_id,
            media_pool_item_id: clip.media_pool_item_id,
            source_name: clip.source_name,
            start_frame,
            end_frame,
            record_frame,
            duration_frames,
        });
        record_frame = record_frame.checked_add(duration_frames)
            .ok_or(TimelineError("timeline_duration_overflow"))?;
    }

    let mut warnings = Vec::new();
    if !request.sequence_complete { warnings.push("timeline_sequence_incomplete".into()); }
    let mut preflight = TimelinePreflight {
        token: String::new(),
        timeline_name: name.to_string(),
        mode: request.mode,
        source_timeline_id: request.source_timeline_id,
        timeline_frame_rate: request.timeline_frame_rate,
        sequence_revision: request.sequence_revision,
        sequence_complete: request.sequence_complete,
        total_frames: record_frame,
        clips,
        warnings,
    };
    let canonical = serde_json::to_vec(&preflight).map_err(|_| TimelineError("timeline_preflight_serialize_failed"))?;
    preflight.token = format!("{:x}", Sha256::digest(canonical));
    Ok(preflight)
}

pub fn validate_write_receipt(
    preflight: &TimelinePreflight,
    receipt: &TimelineWriteReceipt,
) -> Result<(), TimelineError> {
    let expected_items = preflight.clips.len();
    let verified_clips = receipt.clips.iter().zip(&preflight.clips).all(|(written, expected)| {
        written.sequence_item_id == expected.sequence_item_id
            && written.media_pool_item_id == expected.media_pool_item_id
            && !written.timeline_item_id.trim().is_empty()
            && written.start_frame == expected.start_frame
            && written.end_frame == expected.end_frame
    });
    if receipt.preflight_token != preflight.token
        || receipt.timeline_id.trim().is_empty()
        || receipt.timeline_name != preflight.timeline_name
        || receipt.status != TimelineWriteStatus::Completed
        || receipt.expected_items != expected_items
        || receipt.appended_items != expected_items
        || receipt.marker_count != expected_items
        || receipt.clips.len() != expected_items
        || !verified_clips
    {
        return Err(TimelineError("timeline_receipt_verification_failed"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> TimelinePreflightRequest {
        TimelinePreflightRequest {
            timeline_name: "AutoSubs montaje".into(),
            mode: TimelineWriteMode::New,
            source_timeline_id: None,
            timeline_frame_rate: 30.0,
            sequence_revision: 3,
            sequence_complete: true,
            clips: vec![TimelineClipInput {
                sequence_item_id: "s1".into(),
                media_pool_item_id: "m1".into(),
                source_name: "clip.mov".into(),
                start_seconds: 1.25,
                end_seconds: 2.5,
                source_frame_rate: 24.0,
                source_duration_seconds: 10.0,
            }],
        }
    }

    #[test]
    fn maps_half_open_seconds_to_inclusive_source_frames() {
        let result = build_preflight(request()).unwrap();
        assert_eq!(result.clips[0].start_frame, 30);
        assert_eq!(result.clips[0].end_frame, 59);
        assert_eq!(result.clips[0].duration_frames, 38);
        assert_eq!(result.total_frames, 38);
    }

    #[test]
    fn places_clips_contiguously_and_is_deterministic() {
        let mut input = request();
        input.clips.push(TimelineClipInput {
            sequence_item_id: "s2".into(), media_pool_item_id: "m2".into(), source_name: "two.mov".into(),
            start_seconds: 0.0, end_seconds: 1.0, source_frame_rate: 30.0,
            source_duration_seconds: 2.0,
        });
        let first = build_preflight(input.clone()).unwrap();
        let second = build_preflight(input).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.clips[1].record_frame, first.clips[0].duration_frames);
    }

    #[test]
    fn rejects_non_finite_ranges_and_missing_duplicate_source() {
        let mut input = request();
        input.clips[0].end_seconds = f64::NAN;
        assert_eq!(build_preflight(input).unwrap_err().code(), "timeline_source_range_invalid");
        let mut duplicate = request();
        duplicate.mode = TimelineWriteMode::Duplicate;
        assert_eq!(build_preflight(duplicate).unwrap_err().code(), "timeline_duplicate_source_required");
    }

    #[test]
    fn marks_incomplete_sequence_without_blocking_preflight() {
        let mut input = request();
        input.sequence_complete = false;
        let result = build_preflight(input).unwrap();
        assert_eq!(result.warnings, vec!["timeline_sequence_incomplete"]);
    }

    #[test]
    fn rejects_ranges_beyond_the_source_duration() {
        let mut input = request();
        input.clips[0].end_seconds = 10.1;
        assert_eq!(
            build_preflight(input).unwrap_err().code(),
            "timeline_source_range_out_of_bounds"
        );
    }

    #[test]
    fn validates_complete_receipts_and_rejects_mismatched_counts() {
        let preflight = build_preflight(request()).unwrap();
        let clip = &preflight.clips[0];
        let mut receipt = TimelineWriteReceipt {
            preflight_token: preflight.token.clone(),
            timeline_id: "timeline-1".into(),
            timeline_name: preflight.timeline_name.clone(),
            status: TimelineWriteStatus::Completed,
            appended_items: 1,
            expected_items: 1,
            marker_count: 1,
            clips: vec![TimelineWrittenClip {
                sequence_item_id: clip.sequence_item_id.clone(),
                media_pool_item_id: clip.media_pool_item_id.clone(),
                timeline_item_id: "timeline-item-1".into(),
                start_frame: clip.start_frame,
                end_frame: clip.end_frame,
                record_frame: clip.record_frame,
                marker_frame: clip.record_frame,
            }],
            published_at: None,
            detail: None,
        };
        assert_eq!(validate_write_receipt(&preflight, &receipt), Ok(()));

        receipt.marker_count = 0;
        assert_eq!(
            validate_write_receipt(&preflight, &receipt).unwrap_err().code(),
            "timeline_receipt_verification_failed"
        );
    }
}
