import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

import type {
  AnalysisAssetSnapshot,
  AnalysisConfig,
  AnalysisJob,
  AnalysisJobEvent,
  AnalysisJobSummary,
} from '@/types'

export interface StartAnalysisRequest {
  folderId: string
  folderName: string
  timelineId: string
  timelineName: string
  includeSubfolders: boolean
  assets: AnalysisAssetSnapshot[]
  config: AnalysisConfig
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

export function startAnalysisJob(request: StartAnalysisRequest): Promise<AnalysisJob> {
  return invoke('start_analysis_job', { request })
}

export function getAnalysisJob(jobId: string): Promise<AnalysisJob> {
  return invoke('get_analysis_job', { jobId })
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

export function listenToAnalysisJobs(handler: (event: AnalysisJobEvent) => void): Promise<UnlistenFn> {
  return listen<AnalysisJobEvent>('analysis-job-event', (event) => handler(event.payload))
}
