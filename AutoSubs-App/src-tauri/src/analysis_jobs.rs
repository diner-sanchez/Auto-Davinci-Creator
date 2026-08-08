use analysis_engine::{
    ANALYZER_VERSION, AnalysisConfig, AnalysisEvent, AnalysisHealth, AnalysisJob, AnalysisStage,
    AnalysisStore, EventKind, HighlightConfig, HighlightReviewStatus, MediaAssetSnapshot, StageRecord,
    TimelineWriteRecord, TranscriptResult, TranscriptSpan, TranscriptWord, analyze_pcm, fingerprint,
    parse_ffmpeg_scene_scores, semantic_segments, stage_input_hash,
};
use archetype_engine::{
    ArchetypeDefinition, ArchetypeSelection, ArchetypeStore, CandidateReviewStatus,
    SequenceCandidate, SequencePlan, generate_sequence_plan as plan_sequence,
    normalize_sequence_plan, replace_sequence_item as replace_planned_item, validate_sequence_plan,
};
use chrono::Utc;
use highlight_engine::{SCORER_VERSION, rank_and_deduplicate, score_asset};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use timeline_engine::{
    TimelineClipInput, TimelinePreflight, TimelinePreflightRequest, TimelineWriteMode,
    TimelineWriteReceipt, build_preflight, validate_write_receipt,
};
use uuid::Uuid;

use crate::transcription_api::FrontendTranscribeOptions;

#[derive(Clone)]
pub struct AnalysisManager {
    store: Arc<AnalysisStore>,
    archetypes: Arc<ArchetypeStore>,
    jobs: Arc<Mutex<HashMap<Uuid, AnalysisJob>>>,
    cancellations: Arc<Mutex<HashMap<Uuid, Arc<AtomicBool>>>>,
    worker_active: Arc<AtomicBool>,
}

impl AnalysisManager {
    pub fn initialize<R: Runtime>(app: &AppHandle<R>) -> Result<Self, String> {
        let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
        let store = AnalysisStore::new(&data, cache).map_err(|e| e.to_string())?;
        let archetypes = ArchetypeStore::new(&data).map_err(|e| e.code().to_string())?;
        let repaired_backups = store
            .repair_non_finite_audio_jobs()
            .map_err(|e| e.to_string())?;
        for backup in &repaired_backups {
            tracing::warn!(
                backup = %backup.display(),
                "repaired legacy analysis with non-finite audio; original preserved"
            );
        }
        let mut jobs = HashMap::new();
        let (stored_jobs, warnings) = store.list_jobs_with_warnings().map_err(|e| e.to_string())?;
        for warning in &warnings {
            tracing::warn!(
                path = %warning.path.display(),
                "analysis job could not be restored: {}",
                warning.detail
            );
        }
        let mut discarded_drafts = 0;
        let mut cleanup_failures = 0;
        for mut job in stored_jobs {
            let upgraded = job.upgrade_to_current_schema();
            if should_discard_unsaved_job(&job) {
                match store.delete_job(job.id) {
                    Ok(()) => {
                        discarded_drafts += 1;
                        continue;
                    }
                    Err(error) => {
                        cleanup_failures += 1;
                        tracing::warn!(
                            job_id = %job.id,
                            "terminal analysis draft could not be discarded: {error}"
                        );
                    }
                }
            }
            if matches!(
                job.stage,
                AnalysisStage::Preprocessing
                    | AnalysisStage::Transcribing
                    | AnalysisStage::ShotDetection
                    | AnalysisStage::AudioAnalysis
                    | AnalysisStage::SemanticSegmentation
                    | AnalysisStage::HighlightScoring
            ) {
                job.stage = AnalysisStage::Queued;
                job.cancel_requested = false;
                job.updated_at = Utc::now();
                store.save_job(&job).map_err(|e| e.to_string())?;
            } else if upgraded {
                store.save_job(&job).map_err(|e| e.to_string())?;
            }
            jobs.insert(job.id, job);
        }
        tracing::info!(
            restored_jobs = jobs.len(),
            discarded_drafts,
            cleanup_failures,
            repaired_jobs = repaired_backups.len(),
            load_warnings = warnings.len(),
            "analysis history initialized"
        );
        Ok(Self {
            store: Arc::new(store),
            archetypes: Arc::new(archetypes),
            jobs: Arc::new(Mutex::new(jobs)),
            cancellations: Arc::new(Mutex::new(HashMap::new())),
            worker_active: Arc::new(AtomicBool::new(false)),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartAnalysisRequest {
    pub folder_id: String,
    pub folder_name: String,
    #[serde(default)]
    pub timeline_id: String,
    #[serde(default)]
    pub timeline_name: String,
    #[serde(default)]
    pub timeline_frame_rate: Option<f64>,
    pub include_subfolders: bool,
    pub assets: Vec<MediaAssetSnapshot>,
    #[serde(default)]
    pub config: AnalysisConfig,
    #[serde(default)]
    pub highlight_config: HighlightConfig,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisJobSummary {
    pub id: Uuid,
    pub folder_name: String,
    pub timeline_name: String,
    pub health: AnalysisHealth,
    pub stage: AnalysisStage,
    pub progress: f32,
    pub asset_count: usize,
    pub ready_asset_count: usize,
    pub failed_asset_count: usize,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
    pub is_saved: bool,
    pub saved_at: Option<chrono::DateTime<Utc>>,
}

impl From<&AnalysisJob> for AnalysisJobSummary {
    fn from(job: &AnalysisJob) -> Self {
        Self {
            id: job.id,
            folder_name: job.folder_name.clone(),
            timeline_name: job.timeline_name.clone(),
            health: job.health,
            stage: job.stage,
            progress: job.progress,
            asset_count: job.assets.len(),
            ready_asset_count: job
                .assets
                .iter()
                .filter(|a| a.stage == AnalysisStage::ReadyForReview)
                .count(),
            failed_asset_count: job
                .assets
                .iter()
                .filter(|a| a.stage == AnalysisStage::Failed)
                .count(),
            created_at: job.created_at,
            updated_at: job.updated_at,
            is_saved: job.is_saved,
            saved_at: job.saved_at,
        }
    }
}

fn is_terminal_stage(stage: AnalysisStage) -> bool {
    matches!(
        stage,
        AnalysisStage::ReadyForReview | AnalysisStage::Failed | AnalysisStage::Cancelled
    )
}

fn should_discard_unsaved_job(job: &AnalysisJob) -> bool {
    !job.is_saved && is_terminal_stage(job.stage)
}

#[tauri::command]
pub async fn start_analysis_job<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AnalysisManager>,
    request: StartAnalysisRequest,
) -> Result<AnalysisJob, String> {
    if request.folder_id.trim().is_empty() {
        return Err("analysis_folder_required".into());
    }
    if request.assets.is_empty() {
        return Err("analysis_no_assets".into());
    }
    validate_highlight_config(&request.highlight_config)?;
    for asset in &request.assets {
        asset.validate_local().map_err(|e| e.code().to_string())?;
    }
    if request.timeline_frame_rate.is_some_and(|rate| !rate.is_finite() || rate <= 0.0) {
        return Err("analysis_timeline_frame_rate_invalid".into());
    }
    let mut job = AnalysisJob::new(
        request.folder_id,
        request.folder_name,
        request.timeline_id,
        request.timeline_name,
        request.include_subfolders,
        request.config,
        request.assets,
    );
    job.timeline_frame_rate = request.timeline_frame_rate;
    job.highlight_config = request.highlight_config;
    job.transition(AnalysisStage::Queued)
        .map_err(|e| e.to_string())?;
    state.store.save_job(&job).map_err(|e| e.to_string())?;
    state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .insert(job.id, job.clone());
    spawn_worker(app, state.inner().clone());
    Ok(job)
}

#[tauri::command]
pub fn list_analysis_jobs(
    state: tauri::State<'_, AnalysisManager>,
) -> Result<Vec<AnalysisJobSummary>, String> {
    let mut jobs: Vec<_> = state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .values()
        .map(AnalysisJobSummary::from)
        .collect();
    jobs.sort_by_key(|job| std::cmp::Reverse(job.created_at));
    Ok(jobs)
}

#[tauri::command]
pub fn get_analysis_job(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
) -> Result<AnalysisJob, String> {
    state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .get(&job_id)
        .cloned()
        .ok_or_else(|| "analysis_job_not_found".into())
}

#[tauri::command]
pub fn save_analysis_job(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
) -> Result<AnalysisJob, String> {
    let current = get_job(&state, job_id)?;
    if current.stage != AnalysisStage::ReadyForReview {
        return Err("analysis_job_not_ready_to_save".into());
    }
    if current.is_saved {
        return Ok(current);
    }

    let mut snapshot = current;
    let saved_at = Utc::now();
    snapshot.is_saved = true;
    snapshot.saved_at = Some(saved_at);
    snapshot.updated_at = saved_at;
    let verified = state
        .store
        .save_job_verified(&snapshot)
        .map_err(|error| error.to_string())?;
    if !verified.is_saved || verified.saved_at.is_none() || verified.id != job_id {
        return Err("analysis_save_verification_failed".into());
    }
    state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .insert(job_id, verified.clone());
    Ok(verified)
}

#[tauri::command]
pub async fn cancel_analysis_job(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
) -> Result<(), String> {
    let token = state
        .cancellations
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .entry(job_id)
        .or_insert_with(|| Arc::new(AtomicBool::new(false)))
        .clone();
    token.store(true, Ordering::SeqCst);
    update_job(&state, job_id, |job| {
        job.cancel_requested = true;
        job.updated_at = Utc::now();
    })?;
    crate::transcription_api::cancel_transcription().await?;
    Ok(())
}

#[tauri::command]
pub async fn retry_analysis_job<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
) -> Result<AnalysisJob, String> {
    let job = update_job(&state, job_id, |job| {
        if matches!(
            job.stage,
            AnalysisStage::Failed | AnalysisStage::Cancelled | AnalysisStage::ReadyForReview
        ) {
            job.stage = AnalysisStage::Queued;
            job.progress = 0.0;
            job.cancel_requested = false;
            job.completed_at = None;
            job.attempts += 1;
            job.updated_at = Utc::now();
        }
    })?;
    state
        .cancellations
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .insert(job_id, Arc::new(AtomicBool::new(false)));
    spawn_worker(app, state.inner().clone());
    Ok(job)
}

#[tauri::command]
pub fn delete_analysis_job(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
) -> Result<(), String> {
    let stage = state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .get(&job_id)
        .map(|j| j.stage)
        .ok_or("analysis_job_not_found")?;
    if !is_terminal_stage(stage) {
        return Err("analysis_job_active".into());
    }
    state.store.delete_job(job_id).map_err(|e| e.to_string())?;
    state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .remove(&job_id);
    Ok(())
}

#[tauri::command]
pub fn list_archetypes(
    state: tauri::State<'_, AnalysisManager>,
) -> Result<Vec<ArchetypeDefinition>, String> {
    state
        .archetypes
        .list()
        .map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn save_archetype(
    state: tauri::State<'_, AnalysisManager>,
    definition: ArchetypeDefinition,
) -> Result<ArchetypeDefinition, String> {
    state
        .archetypes
        .save(definition)
        .map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn duplicate_archetype(
    state: tauri::State<'_, AnalysisManager>,
    archetype_id: String,
    name: String,
) -> Result<ArchetypeDefinition, String> {
    state
        .archetypes
        .duplicate(&archetype_id, &name)
        .map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn import_archetype(
    state: tauri::State<'_, AnalysisManager>,
    json: String,
) -> Result<ArchetypeDefinition, String> {
    state
        .archetypes
        .import_json(&json)
        .map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn export_archetype(
    state: tauri::State<'_, AnalysisManager>,
    archetype_id: String,
) -> Result<String, String> {
    state
        .archetypes
        .export_json(&archetype_id)
        .map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn delete_archetype(
    state: tauri::State<'_, AnalysisManager>,
    archetype_id: String,
) -> Result<(), String> {
    let in_use = state
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .values()
        .any(|job| {
            job.archetype_selection
                .as_ref()
                .is_some_and(|selection| selection.archetype_id == archetype_id)
        });
    if in_use {
        return Err("archetype_in_use".into());
    }
    state
        .archetypes
        .delete(&archetype_id)
        .map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn generate_sequence_plan(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    selection: ArchetypeSelection,
) -> Result<AnalysisJob, String> {
    let source = get_job(&state, job_id)?;
    if source.stage != AnalysisStage::ReadyForReview {
        return Err("sequence_job_not_ready".into());
    }
    let definition = state
        .archetypes
        .get(&selection.archetype_id)
        .map_err(|error| error.code().to_string())?;
    let language = detected_sequence_language(&source)?;
    let candidates = sequence_candidates(&source);
    if candidates.is_empty() {
        return Err("sequence_no_candidates".into());
    }
    let plan = plan_sequence(
        &definition,
        &selection,
        &language,
        &candidates,
        source.sequence_plan.as_ref(),
    )
    .map_err(|error| error.code().to_string())?;
    update_job(&state, job_id, move |job| {
        job.archetype_selection = Some(selection);
        job.sequence_plan = Some(plan);
    })
}

#[tauri::command]
pub fn update_sequence_plan(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    mut plan: SequencePlan,
) -> Result<AnalysisJob, String> {
    let source = get_job(&state, job_id)?;
    if source.stage != AnalysisStage::ReadyForReview {
        return Err("sequence_job_not_ready".into());
    }
    let definition = state
        .archetypes
        .get(&plan.archetype_id)
        .map_err(|error| error.code().to_string())?;
    let candidates = sequence_candidates(&source);
    plan.revision = source
        .sequence_plan
        .as_ref()
        .map_or(1, |current| current.revision.saturating_add(1));
    normalize_sequence_plan(&definition, &mut plan);
    validate_sequence_plan(&definition, &plan, &candidates)
        .map_err(|error| error.code().to_string())?;
    let selection = ArchetypeSelection {
        archetype_id: plan.archetype_id.clone(),
        target_duration_seconds: plan.target_duration_seconds,
        format: plan.format,
    };
    update_job(&state, job_id, move |job| {
        job.archetype_selection = Some(selection);
        job.sequence_plan = Some(plan);
    })
}

#[tauri::command]
pub fn replace_sequence_item(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    item_id: String,
) -> Result<AnalysisJob, String> {
    let source = get_job(&state, job_id)?;
    let plan = source
        .sequence_plan
        .as_ref()
        .ok_or("sequence_plan_not_found")?;
    let definition = state
        .archetypes
        .get(&plan.archetype_id)
        .map_err(|error| error.code().to_string())?;
    let candidates = sequence_candidates(&source);
    let updated = replace_planned_item(&definition, &candidates, plan, &item_id)
        .map_err(|error| error.code().to_string())?;
    update_job(&state, job_id, move |job| {
        job.sequence_plan = Some(updated);
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePublishRequest {
    pub timeline_name: String,
    #[serde(default = "default_timeline_write_mode")]
    pub mode: TimelineWriteMode,
    #[serde(default)]
    pub source_timeline_id: Option<String>,
    pub timeline_frame_rate: f64,
}

fn default_timeline_write_mode() -> TimelineWriteMode {
    TimelineWriteMode::New
}

fn build_job_timeline_preflight(
    manager: &AnalysisManager,
    job_id: Uuid,
    request: TimelinePublishRequest,
) -> Result<TimelinePreflight, String> {
    let job = get_job(manager, job_id)?;
    if job.stage != AnalysisStage::ReadyForReview {
        return Err("timeline_job_not_ready".into());
    }
    let plan = job.sequence_plan.as_ref().ok_or("timeline_sequence_missing")?;
    if let Some(expected_rate) = job.timeline_frame_rate {
        if (expected_rate - request.timeline_frame_rate).abs() > 0.001 {
            return Err("timeline_frame_rate_stale".into());
        }
    }
    if request.mode == TimelineWriteMode::Duplicate {
        let requested_source = request.source_timeline_id.as_deref().unwrap_or_default();
        if job.timeline_id.trim().is_empty() || requested_source != job.timeline_id {
            return Err("timeline_duplicate_source_mismatch".into());
        }
    }
    let assets: HashMap<_, _> = job.assets.iter()
        .map(|asset| (asset.asset.id.as_str(), &asset.asset))
        .collect();
    let mut sequence_items = plan.items.iter().collect::<Vec<_>>();
    sequence_items.sort_by_key(|item| item.order);
    let clips = sequence_items.into_iter().map(|item| {
        let asset = assets.get(item.asset_id.as_str()).ok_or("timeline_asset_missing")?;
        Ok(TimelineClipInput {
            sequence_item_id: item.id.clone(),
            media_pool_item_id: asset.resolve_id.clone(),
            source_name: asset.name.clone(),
            start_seconds: item.start,
            end_seconds: item.end,
            source_frame_rate: asset.frame_rate.unwrap_or(request.timeline_frame_rate),
            source_duration_seconds: asset.duration_seconds,
        })
    }).collect::<Result<Vec<_>, String>>()?;
    build_preflight(TimelinePreflightRequest {
        timeline_name: request.timeline_name,
        mode: request.mode,
        source_timeline_id: request.source_timeline_id,
        timeline_frame_rate: request.timeline_frame_rate,
        sequence_revision: plan.revision,
        sequence_complete: plan.complete,
        clips,
    }).map_err(|error| error.code().to_string())
}

#[tauri::command]
pub fn preflight_sequence_timeline(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    request: TimelinePublishRequest,
) -> Result<TimelinePreflight, String> {
    build_job_timeline_preflight(&state, job_id, request)
}

#[tauri::command]
pub async fn publish_sequence_timeline(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    preflight: TimelinePreflight,
) -> Result<TimelineWriteReceipt, String> {
    let current = build_job_timeline_preflight(&state, job_id, TimelinePublishRequest {
        timeline_name: preflight.timeline_name.clone(),
        mode: preflight.mode,
        source_timeline_id: preflight.source_timeline_id.clone(),
        timeline_frame_rate: preflight.timeline_frame_rate,
    })?;
    if current.token != preflight.token {
        return Err("timeline_preflight_stale".into());
    }
    if get_job(&state, job_id)?.timeline_writes.iter()
        .any(|record| record.preflight_token == current.token)
    {
        return Err("timeline_preflight_already_published".into());
    }

    let body = crate::resolve_bridge::send_resolve_payload(
        serde_json::json!({ "func": "CreateSequenceTimeline", "preflight": current }),
        Duration::from_secs(30),
    ).await?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| format!("timeline_invalid_resolve_response: {error}"))?;
    if value.get("error").and_then(serde_json::Value::as_bool) == Some(true)
        || value.get("error").and_then(serde_json::Value::as_str).is_some()
    {
        let code = value.get("code").and_then(serde_json::Value::as_str)
            .unwrap_or("timeline_write_failed");
        let detail = value.get("detail").and_then(serde_json::Value::as_str)
            .or_else(|| value.get("message").and_then(serde_json::Value::as_str));
        return Err(detail.map_or_else(|| code.to_string(), |detail| format!("{code}: {detail}")));
    }
    let mut receipt: TimelineWriteReceipt = serde_json::from_value(value)
        .map_err(|error| format!("timeline_invalid_write_receipt: {error}"))?;
    validate_write_receipt(&current, &receipt)
        .map_err(|error| format!("timeline_invalid_write_receipt: {}", error.code()))?;
    let published_at = Utc::now();
    receipt.published_at = Some(published_at.to_rfc3339());
    let record = TimelineWriteRecord {
        preflight_token: receipt.preflight_token.clone(),
        timeline_id: receipt.timeline_id.clone(),
        timeline_name: receipt.timeline_name.clone(),
        mode: match current.mode {
            TimelineWriteMode::New => "NEW",
            TimelineWriteMode::Duplicate => "DUPLICATE",
        }.into(),
        sequence_revision: current.sequence_revision,
        appended_items: receipt.appended_items,
        marker_count: receipt.marker_count,
        created_at: published_at,
    };
    update_job(&state, job_id, |job| job.timeline_writes.push(record))?;
    Ok(receipt)
}

fn detected_sequence_language(job: &AnalysisJob) -> Result<String, String> {
    let detected = job
        .assets
        .iter()
        .filter_map(|asset| asset.results.transcript.as_ref())
        .filter_map(|transcript| transcript.language.as_deref())
        .find(|language| !language.trim().is_empty())
        .or(job.config.language.as_deref())
        .unwrap_or_default();
    if detected.eq_ignore_ascii_case("auto") || detected.trim().is_empty() {
        return Err("sequence_language_unknown".into());
    }
    if !archetype_engine::language_is_spanish(detected) {
        return Err("sequence_language_unsupported".into());
    }
    Ok(detected.into())
}

fn sequence_candidates(job: &AnalysisJob) -> Vec<SequenceCandidate> {
    let mut candidates = job
        .assets
        .iter()
        .flat_map(|asset| asset.results.highlights.iter().flatten())
        .map(|candidate| SequenceCandidate {
            id: candidate.id.clone(),
            asset_id: candidate.asset_id.clone(),
            source_path: candidate.source_path.clone(),
            start: candidate.start,
            end: candidate.end,
            transcript: candidate.transcript.clone(),
            existing_score: candidate.total_score,
            review_status: match candidate.review_status {
                HighlightReviewStatus::Pending => CandidateReviewStatus::Pending,
                HighlightReviewStatus::Approved => CandidateReviewStatus::Approved,
                HighlightReviewStatus::Rejected => CandidateReviewStatus::Rejected,
            },
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| left.id.cmp(&right.id));
    candidates
}

#[tauri::command]
pub fn rescore_analysis_job<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    config: HighlightConfig,
) -> Result<AnalysisJob, String> {
    validate_highlight_config(&config)?;
    let source = get_job(&state, job_id)?;
    if !source.assets.iter().any(|asset| {
        asset
            .results
            .segments
            .as_ref()
            .is_some_and(|items| !items.is_empty())
    }) {
        return Err("highlight_no_segments".into());
    }
    update_job(&state, job_id, |job| {
        job.stage = AnalysisStage::HighlightScoring;
        job.highlight_config = config.clone();
        job.completed_at = None;
        job.updated_at = Utc::now();
    })?;
    emit(
        &app,
        AnalysisEvent {
            job_id,
            asset_id: None,
            stage: AnalysisStage::HighlightScoring,
            progress: 95.0,
            kind: EventKind::Progress,
            code: "analysis_highlight_scoring".into(),
            technical_detail: None,
        },
    );
    let asset_count = source.assets.len().max(1);
    for index in 0..source.assets.len() {
        if source.assets[index].results.segments.is_some() {
            score_and_persist_asset(&state, job_id, index, &config)?;
        }
        update_job(&state, job_id, |job| {
            job.progress = 95.0 + 5.0 * (index + 1) as f32 / asset_count as f32;
        })?;
    }
    deduplicate_job_candidates(&state, job_id, &config)?;
    let job = update_job(&state, job_id, |job| {
        job.stage = AnalysisStage::ReadyForReview;
        job.progress = 100.0;
        job.updated_at = Utc::now();
        job.completed_at = Some(job.updated_at);
    })?;
    emit(
        &app,
        AnalysisEvent {
            job_id,
            asset_id: None,
            stage: AnalysisStage::ReadyForReview,
            progress: 100.0,
            kind: EventKind::Completed,
            code: "analysis_highlights_ready".into(),
            technical_detail: None,
        },
    );
    Ok(job)
}

#[tauri::command]
pub fn review_highlight_candidate(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    candidate_id: String,
    status: HighlightReviewStatus,
) -> Result<AnalysisJob, String> {
    let mut found = false;
    let job = update_job(&state, job_id, |job| {
        for asset in &mut job.assets {
            if let Some(candidates) = &mut asset.results.highlights {
                if let Some(candidate) = candidates.iter_mut().find(|item| item.id == candidate_id)
                {
                    candidate.review_status = status;
                    found = true;
                }
            }
        }
        job.updated_at = Utc::now();
    })?;
    if !found {
        return Err("highlight_candidate_not_found".into());
    }
    for asset in &job.assets {
        if let (Some(fingerprint), Some(candidates)) =
            (&asset.fingerprint, &asset.results.highlights)
        {
            state
                .store
                .save_artifact(fingerprint, "highlights", candidates)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(job)
}

#[tauri::command]
pub fn review_all_highlight_candidates(
    state: tauri::State<'_, AnalysisManager>,
    job_id: Uuid,
    status: HighlightReviewStatus,
) -> Result<AnalysisJob, String> {
    let job = update_job(&state, job_id, |job| {
        set_all_highlight_review_status(job, status);
    })?;
    persist_highlight_artifacts(&state, &job)?;
    Ok(job)
}

fn set_all_highlight_review_status(job: &mut AnalysisJob, status: HighlightReviewStatus) -> usize {
    let mut changed = 0;
    for asset in &mut job.assets {
        if let Some(candidates) = &mut asset.results.highlights {
            for candidate in candidates {
                if candidate.review_status != status {
                    candidate.review_status = status;
                    changed += 1;
                }
            }
        }
    }
    changed
}

fn persist_highlight_artifacts(manager: &AnalysisManager, job: &AnalysisJob) -> Result<(), String> {
    for asset in &job.assets {
        if let (Some(fingerprint), Some(candidates)) =
            (&asset.fingerprint, &asset.results.highlights)
        {
            manager
                .store
                .save_artifact(fingerprint, "highlights", candidates)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn spawn_worker<R: Runtime>(app: AppHandle<R>, manager: AnalysisManager) {
    if manager
        .worker_active
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            let next = manager.jobs.lock().ok().and_then(|jobs| {
                jobs.values()
                    .filter(|j| j.stage == AnalysisStage::Queued)
                    .min_by_key(|j| j.created_at)
                    .map(|j| j.id)
            });
            let Some(job_id) = next else {
                break;
            };
            if let Err(error) = run_job(app.clone(), manager.clone(), job_id).await {
                tracing::error!(job_id = %job_id, "analysis job runner failed: {}", error);
                let _ = update_job(&manager, job_id, |job| {
                    job.stage = AnalysisStage::Failed;
                    job.updated_at = Utc::now();
                    job.completed_at = Some(job.updated_at);
                });
            }
        }
        manager.worker_active.store(false, Ordering::SeqCst);
        let has_queued = manager
            .jobs
            .lock()
            .is_ok_and(|jobs| jobs.values().any(|job| job.stage == AnalysisStage::Queued));
        if has_queued {
            spawn_worker(app, manager);
        }
    });
}

pub fn resume_pending_jobs<R: Runtime>(app: AppHandle<R>, manager: AnalysisManager) {
    spawn_worker(app, manager);
}

async fn run_job<R: Runtime>(
    app: AppHandle<R>,
    manager: AnalysisManager,
    job_id: Uuid,
) -> Result<(), String> {
    let token = manager
        .cancellations
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .entry(job_id)
        .or_insert_with(|| Arc::new(AtomicBool::new(false)))
        .clone();
    let asset_count = get_job(&manager, job_id)?.assets.len();
    let mut succeeded = 0usize;
    for asset_index in 0..asset_count {
        if token.load(Ordering::SeqCst) {
            finish_cancelled(&app, &manager, job_id)?;
            return Ok(());
        }
        match run_asset(&app, &manager, job_id, asset_index, &token).await {
            Ok(true) => succeeded += 1,
            Ok(false) => {
                finish_cancelled(&app, &manager, job_id)?;
                return Ok(());
            }
            Err(error) => {
                tracing::warn!(job_id = %job_id, asset_index, "asset analysis failed: {}", error);
                update_job(&manager, job_id, |job| {
                    let asset = &mut job.assets[asset_index];
                    asset.stage = AnalysisStage::Failed;
                    asset.error_code = Some(error_code(&error));
                    asset.error_detail = Some(error.clone());
                })?;
                emit(
                    &app,
                    AnalysisEvent {
                        job_id,
                        asset_id: get_job(&manager, job_id)?
                            .assets
                            .get(asset_index)
                            .map(|a| a.asset.id.clone()),
                        stage: AnalysisStage::Failed,
                        progress: 0.0,
                        kind: EventKind::Failure,
                        code: error_code(&error),
                        technical_detail: Some(error),
                    },
                );
            }
        }
        let progress = ((asset_index + 1) as f32 / asset_count as f32) * 100.0;
        update_job(&manager, job_id, |job| job.progress = progress)?;
    }
    if succeeded > 0 {
        let config = get_job(&manager, job_id)?.highlight_config;
        deduplicate_job_candidates(&manager, job_id, &config)?;
    }
    let final_stage = if succeeded > 0 {
        AnalysisStage::ReadyForReview
    } else {
        AnalysisStage::Failed
    };
    update_job(&manager, job_id, |job| {
        job.stage = final_stage;
        job.health = if succeeded > 0 {
            AnalysisHealth::Healthy
        } else {
            AnalysisHealth::Failed
        };
        job.progress = 100.0;
        job.updated_at = Utc::now();
        job.completed_at = Some(job.updated_at);
    })?;
    emit(
        &app,
        AnalysisEvent {
            job_id,
            asset_id: None,
            stage: final_stage,
            progress: 100.0,
            kind: if succeeded > 0 {
                EventKind::Completed
            } else {
                EventKind::Failure
            },
            code: if succeeded > 0 {
                "analysis_job_completed"
            } else {
                "analysis_job_failed"
            }
            .into(),
            technical_detail: None,
        },
    );
    Ok(())
}

async fn run_asset<R: Runtime>(
    app: &AppHandle<R>,
    manager: &AnalysisManager,
    job_id: Uuid,
    index: usize,
    token: &AtomicBool,
) -> Result<bool, String> {
    let job = get_job(manager, job_id)?;
    let asset = job.assets[index].asset.clone();
    let config = job.config.clone();
    asset.validate_local().map_err(|e| e.code().to_string())?;
    let fp = fingerprint(&asset.path, asset.duration_seconds).map_err(|e| e.to_string())?;
    let asset_dir = manager.store.asset_dir(&fp).map_err(|e| e.to_string())?;
    update_job(manager, job_id, |job| {
        let current = &mut job.assets[index];
        current.fingerprint = Some(fp.clone());
        current.attempts += 1;
        current.error_code = None;
        current.error_detail = None;
    })?;

    set_stage(
        app,
        manager,
        job_id,
        index,
        AnalysisStage::Preprocessing,
        5.0,
    )?;
    let normalized = asset_dir.join("normalized.wav");
    let preprocessing_hash = stage_input_hash(
        &fp,
        &serde_json::json!({"sampleRate":16000,"channels":1,"format":"pcm_s16le"}),
        "preprocess-v1",
        &[],
    )
    .map_err(|e| e.to_string())?;
    let cached_preprocess = !config.force
        && normalized.is_file()
        && valid_record(
            manager,
            job_id,
            index,
            AnalysisStage::Preprocessing,
            &preprocessing_hash,
        )?;
    if !cached_preprocess {
        let started = Instant::now();
        crate::audio_preprocess::normalize(
            app.clone(),
            asset.path.clone(),
            normalized.clone(),
            None,
        )
        .await?;
        save_record(
            manager,
            job_id,
            index,
            AnalysisStage::Preprocessing,
            preprocessing_hash,
            hash_file(&normalized)?,
            started.elapsed().as_millis() as u64,
        )?;
    }
    update_job(manager, job_id, |job| {
        job.assets[index].results.normalized_audio = Some(normalized.clone())
    })?;
    if token.load(Ordering::SeqCst) {
        return Ok(false);
    }

    set_stage(
        app,
        manager,
        job_id,
        index,
        AnalysisStage::Transcribing,
        25.0,
    )?;
    let dependency = get_record(manager, job_id, index, AnalysisStage::Preprocessing)?;
    let transcription_hash = stage_input_hash(&fp, &serde_json::json!({"model":config.model,"language":config.language,"gpu":config.enable_gpu,"diarize":config.enable_diarization}), "transcription-adapter-v1", &[&dependency]).map_err(|e| e.to_string())?;
    let transcript = if !config.force
        && asset_dir.join("transcript.json").is_file()
        && valid_record(
            manager,
            job_id,
            index,
            AnalysisStage::Transcribing,
            &transcription_hash,
        )? {
        manager
            .store
            .load_artifact(&fp, "transcript")
            .map_err(|e| e.to_string())?
    } else {
        let started = Instant::now();
        let raw = crate::transcription_api::transcribe_audio(
            app.clone(),
            FrontendTranscribeOptions {
                audio_path: normalized.to_string_lossy().into_owned(),
                offset: Some(0.0),
                model: config.model.clone(),
                lang: config.language.clone(),
                translate: Some(false),
                target_language: None,
                enable_dtw: Some(false),
                enable_gpu: Some(config.enable_gpu),
                enable_diarize: Some(config.enable_diarization),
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
            },
        )
        .await?;
        let converted = convert_transcript(raw);
        manager
            .store
            .save_artifact(&fp, "transcript", &converted)
            .map_err(|e| e.to_string())?;
        save_record(
            manager,
            job_id,
            index,
            AnalysisStage::Transcribing,
            transcription_hash,
            hash_json(&converted)?,
            started.elapsed().as_millis() as u64,
        )?;
        converted
    };
    update_job(manager, job_id, |job| {
        job.assets[index].results.transcript = Some(transcript.clone())
    })?;
    if token.load(Ordering::SeqCst) {
        return Ok(false);
    }

    set_stage(
        app,
        manager,
        job_id,
        index,
        AnalysisStage::ShotDetection,
        50.0,
    )?;
    let transcript_record = get_record(manager, job_id, index, AnalysisStage::Transcribing)?;
    let shots_hash = stage_input_hash(
        &fp,
        &serde_json::json!({"threshold":config.shot_threshold}),
        "ffmpeg-scene-v1",
        &[],
    )
    .map_err(|e| e.to_string())?;
    let shots = if !config.force
        && asset_dir.join("shots.json").is_file()
        && valid_record(
            manager,
            job_id,
            index,
            AnalysisStage::ShotDetection,
            &shots_hash,
        )? {
        manager
            .store
            .load_artifact(&fp, "shots")
            .map_err(|e| e.to_string())?
    } else {
        let started = Instant::now();
        let filter = format!(
            "select=gt(scene\\,{:.6}),metadata=print",
            config.shot_threshold
        );
        let args = vec![
            "-nostdin".into(),
            "-hide_banner".into(),
            "-i".into(),
            asset.path.to_string_lossy().into_owned(),
            "-vf".into(),
            filter,
            "-an".into(),
            "-f".into(),
            "null".into(),
            "-".into(),
        ];
        let (success, _, _, stderr) = crate::audio_preprocess::run_ffmpeg(app, &args)
            .await
            .map_err(|e| e.to_string())?;
        if !success {
            return Err(format!(
                "analysis_shot_detection_failed: {}",
                String::from_utf8_lossy(&stderr)
            ));
        }
        let result = parse_ffmpeg_scene_scores(&String::from_utf8_lossy(&stderr));
        manager
            .store
            .save_artifact(&fp, "shots", &result)
            .map_err(|e| e.to_string())?;
        save_record(
            manager,
            job_id,
            index,
            AnalysisStage::ShotDetection,
            shots_hash,
            hash_json(&result)?,
            started.elapsed().as_millis() as u64,
        )?;
        result
    };
    update_job(manager, job_id, |job| {
        job.assets[index].results.shots = Some(shots.clone())
    })?;
    if token.load(Ordering::SeqCst) {
        return Ok(false);
    }

    set_stage(
        app,
        manager,
        job_id,
        index,
        AnalysisStage::AudioAnalysis,
        70.0,
    )?;
    let preprocess_record = get_record(manager, job_id, index, AnalysisStage::Preprocessing)?;
    let audio_hash = stage_input_hash(&fp, &serde_json::json!({"windowMs":config.audio_window_ms,"silenceDb":config.silence_threshold_db,"minimumSilenceMs":config.minimum_silence_ms}), "audio-features-v2", &[&preprocess_record]).map_err(|e| e.to_string())?;
    let audio = if !config.force
        && asset_dir.join("audio.json").is_file()
        && valid_record(
            manager,
            job_id,
            index,
            AnalysisStage::AudioAnalysis,
            &audio_hash,
        )? {
        manager
            .store
            .load_artifact(&fp, "audio")
            .map_err(|e| e.to_string())?
    } else {
        let started = Instant::now();
        let samples = crate::audio_preprocess::read_normalized_pcm16(&normalized)?;
        let result = analyze_pcm(
            &samples,
            16000,
            config.audio_window_ms,
            config.silence_threshold_db,
            config.minimum_silence_ms,
        );
        manager
            .store
            .save_artifact(&fp, "audio", &result)
            .map_err(|e| e.to_string())?;
        save_record(
            manager,
            job_id,
            index,
            AnalysisStage::AudioAnalysis,
            audio_hash,
            hash_json(&result)?,
            started.elapsed().as_millis() as u64,
        )?;
        result
    };
    update_job(manager, job_id, |job| {
        job.assets[index].results.audio = Some(audio.clone())
    })?;
    if token.load(Ordering::SeqCst) {
        return Ok(false);
    }

    set_stage(
        app,
        manager,
        job_id,
        index,
        AnalysisStage::SemanticSegmentation,
        90.0,
    )?;
    let audio_record = get_record(manager, job_id, index, AnalysisStage::AudioAnalysis)?;
    let shot_record = get_record(manager, job_id, index, AnalysisStage::ShotDetection)?;
    let semantic_hash = stage_input_hash(&fp, &serde_json::json!({"minimum":config.minimum_segment_seconds,"maximum":config.maximum_segment_seconds,"marginMs":config.segment_margin_ms}), "semantic-v1", &[&transcript_record, &shot_record, &audio_record]).map_err(|e| e.to_string())?;
    let segments = if !config.force
        && asset_dir.join("segments.json").is_file()
        && valid_record(
            manager,
            job_id,
            index,
            AnalysisStage::SemanticSegmentation,
            &semantic_hash,
        )? {
        manager
            .store
            .load_artifact(&fp, "segments")
            .map_err(|e| e.to_string())?
    } else {
        let started = Instant::now();
        let result =
            semantic_segments(&transcript, &shots, &audio, &config, asset.duration_seconds);
        manager
            .store
            .save_artifact(&fp, "segments", &result)
            .map_err(|e| e.to_string())?;
        save_record(
            manager,
            job_id,
            index,
            AnalysisStage::SemanticSegmentation,
            semantic_hash,
            hash_json(&result)?,
            started.elapsed().as_millis() as u64,
        )?;
        result
    };
    update_job(manager, job_id, |job| {
        let current = &mut job.assets[index];
        current.results.segments = Some(segments);
    })?;
    if token.load(Ordering::SeqCst) {
        return Ok(false);
    }
    set_stage(
        app,
        manager,
        job_id,
        index,
        AnalysisStage::HighlightScoring,
        95.0,
    )?;
    let highlight_config = get_job(manager, job_id)?.highlight_config;
    score_and_persist_asset(manager, job_id, index, &highlight_config)?;
    update_job(manager, job_id, |job| {
        let current = &mut job.assets[index];
        current.stage = AnalysisStage::ReadyForReview;
        current.progress = 100.0;
    })?;
    emit(
        app,
        AnalysisEvent {
            job_id,
            asset_id: Some(asset.id),
            stage: AnalysisStage::ReadyForReview,
            progress: 100.0,
            kind: EventKind::Completed,
            code: "analysis_asset_completed".into(),
            technical_detail: None,
        },
    );
    Ok(true)
}

fn score_and_persist_asset(
    manager: &AnalysisManager,
    job_id: Uuid,
    index: usize,
    config: &HighlightConfig,
) -> Result<(), String> {
    let job = get_job(manager, job_id)?;
    let asset = job
        .assets
        .get(index)
        .cloned()
        .ok_or("analysis_asset_not_found")?;
    let fingerprint = asset
        .fingerprint
        .as_ref()
        .ok_or("analysis_fingerprint_missing")?;
    let dependency = asset
        .stages
        .get(&AnalysisStage::SemanticSegmentation)
        .ok_or("analysis_stage_record_missing")?;
    let input_hash = stage_input_hash(fingerprint, config, SCORER_VERSION, &[dependency])
        .map_err(|error| error.to_string())?;
    let previous = asset.results.highlights.as_deref().unwrap_or_default();
    let started = Instant::now();
    let candidates = score_asset(&asset, config, previous);
    manager
        .store
        .save_artifact(fingerprint, "highlights", &candidates)
        .map_err(|error| error.to_string())?;
    save_record(
        manager,
        job_id,
        index,
        AnalysisStage::HighlightScoring,
        input_hash,
        hash_json(&candidates)?,
        started.elapsed().as_millis() as u64,
    )?;
    update_job(manager, job_id, |job| {
        job.assets[index].results.highlights = Some(candidates);
    })?;
    Ok(())
}

fn deduplicate_job_candidates(
    manager: &AnalysisManager,
    job_id: Uuid,
    config: &HighlightConfig,
) -> Result<(), String> {
    let source = get_job(manager, job_id)?;
    let mut ranked: Vec<_> = source
        .assets
        .iter()
        .flat_map(|asset| asset.results.highlights.clone().unwrap_or_default())
        .collect();
    rank_and_deduplicate(&mut ranked, config);
    let keep: HashSet<_> = ranked
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect();

    for (index, asset) in source.assets.iter().enumerate() {
        let Some(fingerprint) = asset.fingerprint.as_ref() else {
            continue;
        };
        let mut candidates = asset.results.highlights.clone().unwrap_or_default();
        candidates.retain(|candidate| keep.contains(candidate.id.as_str()));
        candidates.sort_by(|left, right| {
            right
                .total_score
                .partial_cmp(&left.total_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        manager
            .store
            .save_artifact(fingerprint, "highlights", &candidates)
            .map_err(|error| error.to_string())?;
        let output_hash = hash_json(&candidates)?;
        update_job(manager, job_id, |job| {
            job.assets[index].results.highlights = Some(candidates.clone());
            if let Some(record) = job.assets[index]
                .stages
                .get_mut(&AnalysisStage::HighlightScoring)
            {
                record.output_hash = output_hash.clone();
            }
        })?;
    }
    Ok(())
}

fn validate_highlight_config(config: &HighlightConfig) -> Result<(), String> {
    if config.maximum_candidates == 0 || config.maximum_candidates > 500 {
        return Err("highlight_invalid_maximum_candidates".into());
    }
    if !(0.0..=1.0).contains(&config.minimum_score)
        || !(0.0..=1.0).contains(&config.duplicate_similarity)
    {
        return Err("highlight_invalid_config".into());
    }
    let weights = [
        config.weights.text,
        config.weights.audio,
        config.weights.quality,
        config.weights.penalties,
    ];
    if weights
        .iter()
        .any(|weight| !weight.is_finite() || *weight < 0.0)
        || config.weights.text + config.weights.audio + config.weights.quality <= 0.0
    {
        return Err("highlight_invalid_weights".into());
    }
    Ok(())
}

fn set_stage<R: Runtime>(
    app: &AppHandle<R>,
    manager: &AnalysisManager,
    job_id: Uuid,
    index: usize,
    stage: AnalysisStage,
    progress: f32,
) -> Result<(), String> {
    let job = update_job(manager, job_id, |job| {
        job.stage = stage;
        job.updated_at = Utc::now();
        let asset = &mut job.assets[index];
        asset.stage = stage;
        asset.progress = progress;
    })?;
    emit(
        app,
        AnalysisEvent {
            job_id,
            asset_id: job.assets.get(index).map(|a| a.asset.id.clone()),
            stage,
            progress,
            kind: EventKind::Transition,
            code: stage_code(stage).into(),
            technical_detail: None,
        },
    );
    Ok(())
}

fn stage_code(stage: AnalysisStage) -> &'static str {
    match stage {
        AnalysisStage::Discovered => "analysis_stage_discovered",
        AnalysisStage::Queued => "analysis_stage_queued",
        AnalysisStage::Preprocessing => "analysis_stage_preprocessing",
        AnalysisStage::Transcribing => "analysis_stage_transcribing",
        AnalysisStage::ShotDetection => "analysis_stage_shot_detection",
        AnalysisStage::AudioAnalysis => "analysis_stage_audio_analysis",
        AnalysisStage::SemanticSegmentation => "analysis_stage_semantic_segmentation",
        AnalysisStage::HighlightScoring => "analysis_stage_highlight_scoring",
        AnalysisStage::ReadyForReview => "analysis_stage_ready",
        AnalysisStage::Failed => "analysis_stage_failed",
        AnalysisStage::Cancelled => "analysis_stage_cancelled",
    }
}

fn finish_cancelled<R: Runtime>(
    app: &AppHandle<R>,
    manager: &AnalysisManager,
    job_id: Uuid,
) -> Result<(), String> {
    update_job(manager, job_id, |job| {
        job.stage = AnalysisStage::Cancelled;
        job.cancel_requested = false;
        job.updated_at = Utc::now();
        job.completed_at = Some(job.updated_at);
    })?;
    emit(
        app,
        AnalysisEvent {
            job_id,
            asset_id: None,
            stage: AnalysisStage::Cancelled,
            progress: 0.0,
            kind: EventKind::Cancelled,
            code: "analysis_job_cancelled".into(),
            technical_detail: None,
        },
    );
    Ok(())
}

fn get_job(manager: &AnalysisManager, id: Uuid) -> Result<AnalysisJob, String> {
    manager
        .jobs
        .lock()
        .map_err(|_| "analysis_lock_failed")?
        .get(&id)
        .cloned()
        .ok_or_else(|| "analysis_job_not_found".into())
}
fn update_job(
    manager: &AnalysisManager,
    id: Uuid,
    mutate: impl FnOnce(&mut AnalysisJob),
) -> Result<AnalysisJob, String> {
    let snapshot = {
        let mut jobs = manager.jobs.lock().map_err(|_| "analysis_lock_failed")?;
        let job = jobs.get_mut(&id).ok_or("analysis_job_not_found")?;
        mutate(job);
        job.updated_at = Utc::now();
        job.clone()
    };
    manager
        .store
        .save_job(&snapshot)
        .map_err(|e| e.to_string())?;
    Ok(snapshot)
}
fn valid_record(
    manager: &AnalysisManager,
    id: Uuid,
    index: usize,
    stage: AnalysisStage,
    input_hash: &str,
) -> Result<bool, String> {
    Ok(get_job(manager, id)?
        .assets
        .get(index)
        .and_then(|a| a.stages.get(&stage))
        .is_some_and(|r| r.analyzer_version == ANALYZER_VERSION && r.input_hash == input_hash))
}
fn get_record(
    manager: &AnalysisManager,
    id: Uuid,
    index: usize,
    stage: AnalysisStage,
) -> Result<StageRecord, String> {
    get_job(manager, id)?
        .assets
        .get(index)
        .and_then(|a| a.stages.get(&stage))
        .cloned()
        .ok_or_else(|| "analysis_stage_record_missing".into())
}
fn save_record(
    manager: &AnalysisManager,
    id: Uuid,
    index: usize,
    stage: AnalysisStage,
    input_hash: String,
    output_hash: String,
    duration_ms: u64,
) -> Result<(), String> {
    update_job(manager, id, |job| {
        job.assets[index].stages.insert(
            stage,
            StageRecord {
                analyzer_version: ANALYZER_VERSION.into(),
                input_hash,
                output_hash,
                completed_at: Utc::now(),
                duration_ms,
                warnings: vec![],
            },
        );
    })?;
    Ok(())
}
fn hash_json<T: Serialize>(value: &T) -> Result<String, String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
fn hash_file(path: &PathBuf) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
fn error_code(error: &str) -> String {
    let candidate = error
        .split([':', '\n'])
        .next()
        .unwrap_or("analysis_unknown_error")
        .trim();
    if candidate.starts_with("analysis_") {
        candidate.to_string()
    } else {
        "analysis_unknown_error".to_string()
    }
}
fn convert_transcript(raw: crate::transcript_types::Transcript) -> TranscriptResult {
    TranscriptResult {
        language: Some(raw.language),
        spans: raw
            .original_segments
            .into_iter()
            .map(|span| {
                let speaker = span.speaker_id.clone();
                TranscriptSpan {
                    text: span.text,
                    start: span.start,
                    end: span.end,
                    speaker: speaker.clone(),
                    words: span
                        .words
                        .unwrap_or_default()
                        .into_iter()
                        .map(|word| TranscriptWord {
                            text: word.word,
                            start: word.start,
                            end: word.end,
                            probability: word.probability,
                            speaker: speaker.clone(),
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}
fn emit<R: Runtime>(app: &AppHandle<R>, event: AnalysisEvent) {
    let _ = app.emit("analysis-job-event", event);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, status: HighlightReviewStatus) -> analysis_engine::HighlightCandidate {
        analysis_engine::HighlightCandidate {
            id: id.into(),
            asset_id: "asset".into(),
            source_path: PathBuf::from("clip.mp4"),
            start: 0.0,
            end: 10.0,
            transcript: "Candidate".into(),
            total_score: 0.8,
            text_score: 0.8,
            audio_score: 0.8,
            quality_score: 0.8,
            confidence: 0.8,
            reasons: vec![],
            penalties: vec![],
            review_status: status,
        }
    }

    #[test]
    fn bulk_review_updates_mixed_candidates_and_is_idempotent() {
        let asset = MediaAssetSnapshot {
            id: "asset".into(),
            resolve_id: "resolve-asset".into(),
            name: "clip.mp4".into(),
            path: PathBuf::from("clip.mp4"),
            folder_id: "folder".into(),
            folder_path: "folder".into(),
            kind: analysis_engine::MediaKind::Video,
            online: true,
            duration_seconds: 10.0,
            frame_rate: Some(30.0),
            properties: Default::default(),
        };
        let mut job = AnalysisJob::new(
            "folder".into(),
            "Folder".into(),
            "timeline".into(),
            "Timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![asset],
        );
        job.assets[0].results.highlights = Some(vec![
            candidate("pending", HighlightReviewStatus::Pending),
            candidate("approved", HighlightReviewStatus::Approved),
            candidate("rejected", HighlightReviewStatus::Rejected),
        ]);

        assert_eq!(
            set_all_highlight_review_status(&mut job, HighlightReviewStatus::Approved),
            2
        );
        assert!(
            job.assets[0]
                .results
                .highlights
                .as_ref()
                .unwrap()
                .iter()
                .all(|candidate| candidate.review_status == HighlightReviewStatus::Approved)
        );
        assert_eq!(
            set_all_highlight_review_status(&mut job, HighlightReviewStatus::Approved),
            0
        );
        assert_eq!(
            set_all_highlight_review_status(&mut job, HighlightReviewStatus::Pending),
            3
        );
        assert!(
            job.assets[0]
                .results
                .highlights
                .as_ref()
                .unwrap()
                .iter()
                .all(|candidate| candidate.review_status == HighlightReviewStatus::Pending)
        );
    }

    #[test]
    fn cleanup_only_discards_terminal_unsaved_jobs() {
        let mut job = AnalysisJob::new(
            "folder".into(),
            "Folder".into(),
            "timeline".into(),
            "Timeline".into(),
            false,
            AnalysisConfig::default(),
            vec![],
        );
        job.stage = AnalysisStage::ReadyForReview;
        assert!(should_discard_unsaved_job(&job));

        job.is_saved = true;
        assert!(!should_discard_unsaved_job(&job));

        job.is_saved = false;
        job.stage = AnalysisStage::Queued;
        assert!(!should_discard_unsaved_job(&job));
    }

    #[test]
    fn error_codes_do_not_expose_details() {
        assert_eq!(
            error_code("analysis_audio_decode_failed: C:\\secret\\clip.wav"),
            "analysis_audio_decode_failed"
        );
        assert_eq!(
            error_code("I/O error: C:\\secret\\clip.wav"),
            "analysis_unknown_error"
        );
    }

    #[test]
    fn transcription_adapter_preserves_original_timing_probability_and_speaker() {
        let raw = crate::transcript_types::Transcript {
            processing_time_sec: 1,
            language: "es".into(),
            segments: vec![],
            original_segments: vec![crate::transcript_types::Segment {
                start: 12.0,
                end: 13.5,
                text: "Hola".into(),
                speaker_id: Some("speaker-1".into()),
                words: Some(vec![crate::transcript_types::WordTimestamp {
                    word: "Hola".into(),
                    start: 12.1,
                    end: 13.2,
                    probability: Some(0.98),
                }]),
            }],
            speakers: vec![],
        };
        let converted = convert_transcript(raw);
        assert_eq!(converted.language.as_deref(), Some("es"));
        assert_eq!(converted.spans[0].start, 12.0);
        assert_eq!(converted.spans[0].words[0].probability, Some(0.98));
        assert_eq!(
            converted.spans[0].words[0].speaker.as_deref(),
            Some("speaker-1")
        );
    }

    #[test]
    fn highlight_config_rejects_empty_positive_weights() {
        let mut config = HighlightConfig::default();
        config.weights.text = 0.0;
        config.weights.audio = 0.0;
        config.weights.quality = 0.0;
        assert_eq!(
            validate_highlight_config(&config),
            Err("highlight_invalid_weights".into())
        );
    }
}
