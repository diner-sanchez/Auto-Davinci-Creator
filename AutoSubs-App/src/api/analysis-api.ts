import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

import type {
  AnalysisAssetSnapshot,
  AnalysisConfig,
  AnalysisJob,
  AnalysisJobEvent,
  AnalysisJobSummary,
  HighlightConfig,
  HighlightReviewStatus,
} from '@/types'

export interface StartAnalysisRequest {
  folderId: string
  folderName: string
  timelineId: string
  timelineName: string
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

export function listenToAnalysisJobs(handler: (event: AnalysisJobEvent) => void): Promise<UnlistenFn> {
  return listen<AnalysisJobEvent>('analysis-job-event', (event) => handler(event.payload))
}
