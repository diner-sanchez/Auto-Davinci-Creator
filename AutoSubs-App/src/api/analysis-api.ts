import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

import type {
  AnalysisAssetSnapshot,
  AnalysisConfig,
  AnalysisJob,
  AnalysisJobEvent,
  AnalysisJobSummary,
  ArchetypeDefinition,
  ArchetypeSelection,
  HighlightConfig,
  HighlightReviewStatus,
  SequencePlan,
  TimelinePreflight,
  TimelineWriteMode,
  TimelineWriteReceipt,
} from '@/types'

export interface StartAnalysisRequest {
  folderId: string
  folderName: string
  timelineId?: string
  timelineName?: string
  timelineFrameRate?: number
  includeSubfolders: boolean
  assets: AnalysisAssetSnapshot[]
  config: AnalysisConfig
  highlightConfig: HighlightConfig
}

export const defaultAnalysisConfig: AnalysisConfig = {
  model: 'base',
  language: 'auto',
  enableGpu: true,
  enableDiarization: false,
  shotThreshold: 0.35,
  audioWindowMs: 100,
  silenceThresholdDb: -40,
  minimumSilenceMs: 500,
  minimumSegmentSeconds: 3,
  maximumSegmentSeconds: 30,
  segmentMarginMs: 250,
  force: false,
}

export const defaultHighlightConfig: HighlightConfig = {
  maximumCandidates: 20,
  minimumScore: 0.25,
  duplicateSimilarity: 0.82,
  weights: { text: 0.5, audio: 0.25, quality: 0.25, penalties: 0.35 },
}

export function startAnalysisJob(request: StartAnalysisRequest): Promise<AnalysisJob> {
  return invoke('start_analysis_job', { request })
}

export function preflightSequenceTimeline(
  jobId: string,
  request: {
    timelineName: string
    mode: TimelineWriteMode
    sourceTimelineId?: string
    timelineFrameRate: number
  },
): Promise<TimelinePreflight> {
  return invoke('preflight_sequence_timeline', { jobId, request })
}

export function publishSequenceTimeline(
  jobId: string,
  preflight: TimelinePreflight,
): Promise<TimelineWriteReceipt> {
  return invoke('publish_sequence_timeline', { jobId, preflight })
}

export function getAnalysisJob(jobId: string): Promise<AnalysisJob> {
  return invoke('get_analysis_job', { jobId })
}

export function saveAnalysisJob(jobId: string): Promise<AnalysisJob> {
  return invoke('save_analysis_job', { jobId })
}

export function listAnalysisJobs(): Promise<AnalysisJobSummary[]> {
  return invoke('list_analysis_jobs')
}

export function cancelAnalysisJob(jobId: string): Promise<void> {
  return invoke('cancel_analysis_job', { jobId })
}

export function retryAnalysisJob(jobId: string): Promise<AnalysisJob> {
  return invoke('retry_analysis_job', { jobId })
}

export function deleteAnalysisJob(jobId: string): Promise<void> {
  return invoke('delete_analysis_job', { jobId })
}

export function rescoreAnalysisJob(jobId: string, config: HighlightConfig): Promise<AnalysisJob> {
  return invoke('rescore_analysis_job', { jobId, config })
}

export function reviewHighlightCandidate(
  jobId: string,
  candidateId: string,
  status: HighlightReviewStatus,
): Promise<AnalysisJob> {
  return invoke('review_highlight_candidate', { jobId, candidateId, status })
}

export function reviewAllHighlightCandidates(
  jobId: string,
  status: HighlightReviewStatus,
): Promise<AnalysisJob> {
  return invoke('review_all_highlight_candidates', { jobId, status })
}

export function listArchetypes(): Promise<ArchetypeDefinition[]> {
  return invoke('list_archetypes')
}

export function saveArchetype(definition: ArchetypeDefinition): Promise<ArchetypeDefinition> {
  return invoke('save_archetype', { definition })
}

export function duplicateArchetype(archetypeId: string, name: string): Promise<ArchetypeDefinition> {
  return invoke('duplicate_archetype', { archetypeId, name })
}

export function importArchetype(json: string): Promise<ArchetypeDefinition> {
  return invoke('import_archetype', { json })
}

export function exportArchetype(archetypeId: string): Promise<string> {
  return invoke('export_archetype', { archetypeId })
}

export function deleteArchetype(archetypeId: string): Promise<void> {
  return invoke('delete_archetype', { archetypeId })
}

export function generateSequencePlan(jobId: string, selection: ArchetypeSelection): Promise<AnalysisJob> {
  return invoke('generate_sequence_plan', { jobId, selection })
}

export function updateSequencePlan(jobId: string, plan: SequencePlan): Promise<AnalysisJob> {
  return invoke('update_sequence_plan', { jobId, plan })
}

export function replaceSequenceItem(jobId: string, itemId: string): Promise<AnalysisJob> {
  return invoke('replace_sequence_item', { jobId, itemId })
}

export function listenToAnalysisJobs(handler: (event: AnalysisJobEvent) => void): Promise<UnlistenFn> {
  return listen<AnalysisJobEvent>('analysis-job-event', (event) => handler(event.payload))
}
