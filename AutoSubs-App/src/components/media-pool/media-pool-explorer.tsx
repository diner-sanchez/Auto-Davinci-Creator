import * as React from "react"
import {
  AlertCircle,
  CheckCircle2,
  ChevronRight,
  FileAudio,
  FileImage,
  FileQuestion,
  FileVideo,
  Film,
  Folder,
  FolderOpen,
  History,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Square,
  Trash2,
} from "lucide-react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  getFolderContents,
  getMediaPoolFolders,
  getTimelines,
  validateExplorerSelection,
} from "@/api/resolve-api"
import {
  cancelAnalysisJob,
  defaultAnalysisConfig,
  defaultHighlightConfig,
  deleteAnalysisJob,
  getAnalysisJob,
  listenToAnalysisJobs,
  listAnalysisJobs,
  retryAnalysisJob,
  rescoreAnalysisJob,
  reviewAllHighlightCandidates,
  reviewHighlightCandidate,
  saveAnalysisJob,
  startAnalysisJob,
} from "@/api/analysis-api"
import { Badge } from "@/components/ui/badge"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Progress } from "@/components/ui/progress"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { cn } from "@/lib/utils"
import { SequencePlannerPanel } from "@/components/media-pool/sequence-planner-panel"
import { useSettingsStore } from "@/stores/settings-store"
import type {
  ExplorerValidation,
  AnalysisJob,
  AnalysisJobSummary,
  MediaPoolFolder,
  MediaPoolItem,
  ResolveTimeline,
  HighlightReviewStatus,
} from "@/types"

const isAnalysisTerminal = (stage: AnalysisJob['stage']) =>
  ['READY_FOR_REVIEW', 'FAILED', 'CANCELLED'].includes(stage)

const isEligibleAnalysisItem = (item: MediaPoolItem) =>
  item.eligible && !item.offline && Boolean(item.filePath) &&
  (item.kind === "video" || item.kind === "audio" || item.kind === "compound")

function parseMediaDuration(value: string, frameRate: string): number {
  const numeric = Number(value)
  if (Number.isFinite(numeric) && numeric >= 0) return numeric
  const parts = value.split(":").map(Number)
  if (parts.some((part) => !Number.isFinite(part))) return 0
  if (parts.length === 4) {
    const fps = Number(frameRate) || 30
    return parts[0] * 3600 + parts[1] * 60 + parts[2] + parts[3] / fps
  }
  if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2]
  return 0
}

function FolderRow({
  folder,
  selectedId,
  onSelect,
  depth = 0,
}: {
  folder: MediaPoolFolder
  selectedId: string
  onSelect: (folder: MediaPoolFolder) => void
  depth?: number
}) {
  const [expanded, setExpanded] = React.useState(true)
  const selected = folder.id === selectedId
  return (
    <>
      <button
        type="button"
        className={cn(
          "flex w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted",
          selected && "bg-primary/10 text-primary",
        )}
        style={{ paddingLeft: `${8 + depth * 14}px` }}
        onClick={() => onSelect(folder)}
      >
        {folder.children.length > 0 ? (
          <ChevronRight
            className={cn("size-3.5 shrink-0 transition-transform", expanded && "rotate-90")}
            onClick={(event) => {
              event.stopPropagation()
              setExpanded((value) => !value)
            }}
          />
        ) : <span className="w-3.5" />}
        {selected ? <FolderOpen className="size-4 shrink-0" /> : <Folder className="size-4 shrink-0" />}
        <span className="min-w-0 flex-1 truncate">{folder.name}</span>
        <span className="text-xs text-muted-foreground">{folder.clipCount}</span>
      </button>
      {expanded && folder.children.map((child) => (
        <FolderRow
          key={child.id}
          folder={child}
          selectedId={selectedId}
          onSelect={onSelect}
          depth={depth + 1}
        />
      ))}
    </>
  )
}

function MediaKindIcon({ item }: { item: MediaPoolItem }) {
  const className = "size-4 shrink-0"
  if (item.kind === "video" || item.kind === "compound") return <FileVideo className={className} />
  if (item.kind === "audio") return <FileAudio className={className} />
  if (item.kind === "image") return <FileImage className={className} />
  if (item.kind === "timeline") return <Film className={className} />
  return <FileQuestion className={className} />
}

export function MediaPoolExplorer() {
  const { t, i18n } = useTranslation()
  const savedIncludeSubfolders = useSettingsStore((state) => state.includeMediaPoolSubfolders)
  const updateSetting = useSettingsStore((state) => state.updateSetting)
  const [root, setRoot] = React.useState<MediaPoolFolder | null>(null)
  const [projectName, setProjectName] = React.useState("")
  const [selectedFolder, setSelectedFolder] = React.useState<MediaPoolFolder | null>(null)
  const [selectedTimelineId, setSelectedTimelineId] = React.useState("")
  const [timelines, setTimelines] = React.useState<ResolveTimeline[]>([])
  const [items, setItems] = React.useState<MediaPoolItem[]>([])
  const [selectedAssetIds, setSelectedAssetIds] = React.useState<Set<string>>(() => new Set())
  const [selectedItem, setSelectedItem] = React.useState<MediaPoolItem | null>(null)
  const [includeSubfolders, setIncludeSubfolders] = React.useState(savedIncludeSubfolders)
  const [query, setQuery] = React.useState("")
  const [validation, setValidation] = React.useState<ExplorerValidation | null>(null)
  const [loading, setLoading] = React.useState(true)
  const [folderLoading, setFolderLoading] = React.useState(false)
  const [error, setError] = React.useState("")
  const [analysisJob, setAnalysisJob] = React.useState<AnalysisJob | null>(null)
  const [analysisJobs, setAnalysisJobs] = React.useState<AnalysisJobSummary[]>([])
  const [historyLoading, setHistoryLoading] = React.useState(true)
  const [historyError, setHistoryError] = React.useState("")
  const [analysisBusy, setAnalysisBusy] = React.useState(false)
  const [highlightConfig, setHighlightConfig] = React.useState(defaultHighlightConfig)
  const [bulkReviewStatus, setBulkReviewStatus] = React.useState<HighlightReviewStatus | null>(null)
  const [deleteConfirmationOpen, setDeleteConfirmationOpen] = React.useState(false)

  const loadAnalysisHistory = React.useCallback(async (preferredJobId?: string) => {
    setHistoryLoading(true)
    setHistoryError("")
    try {
      const jobs = await listAnalysisJobs()
      setAnalysisJobs(jobs)
      if (jobs.length === 0) {
        setAnalysisJob(null)
        updateSetting("selectedAnalysisJobId", "")
        return
      }
      const active = jobs.find((job) => !isAnalysisTerminal(job.stage))
      const persistedId = preferredJobId ?? useSettingsStore.getState().selectedAnalysisJobId
      const selected = active
        ?? jobs.find((job) => job.id === persistedId)
        ?? jobs.find((job) => job.isSaved)
        ?? jobs[0]
      const job = await getAnalysisJob(selected.id)
      setAnalysisJob(job)
      updateSetting("selectedAnalysisJobId", job.id)
    } catch (reason) {
      setHistoryError(reason instanceof Error ? reason.message : String(reason))
    } finally {
      setHistoryLoading(false)
    }
  }, [updateSetting])

  const selectAnalysisJob = React.useCallback(async (jobId: string) => {
    setHistoryLoading(true)
    setHistoryError("")
    try {
      const job = await getAnalysisJob(jobId)
      setAnalysisJob(job)
      updateSetting("selectedAnalysisJobId", job.id)
    } catch (reason) {
      setHistoryError(reason instanceof Error ? reason.message : String(reason))
      await loadAnalysisHistory()
    } finally {
      setHistoryLoading(false)
    }
  }, [loadAnalysisHistory, updateSetting])

  React.useEffect(() => {
    let disposed = false
    let unlisten: (() => void) | undefined
    void listenToAnalysisJobs((event) => {
      if (disposed) return
      setAnalysisJob((current) => {
        if (current?.id !== event.jobId) return current
        void Promise.all([getAnalysisJob(event.jobId), listAnalysisJobs()]).then(([job, jobs]) => {
          if (!disposed) {
            setAnalysisJob(job)
            setAnalysisJobs(jobs)
          }
        }).catch((reason) => {
          if (!disposed) setHistoryError(reason instanceof Error ? reason.message : String(reason))
        })
        return current
      })
    }).then((cleanup) => { if (disposed) cleanup(); else unlisten = cleanup })
    return () => { disposed = true; unlisten?.() }
  }, [])

  React.useEffect(() => {
    void loadAnalysisHistory()
  }, [loadAnalysisHistory])

  React.useEffect(() => {
    if (!analysisJob || ['READY_FOR_REVIEW', 'FAILED', 'CANCELLED'].includes(analysisJob.stage)) return
    const timer = window.setInterval(() => {
      void getAnalysisJob(analysisJob.id).then(setAnalysisJob).catch(() => undefined)
    }, 750)
    return () => window.clearInterval(timer)
  }, [analysisJob?.id, analysisJob?.stage])

  React.useEffect(() => {
    if (analysisJob?.highlightConfig) setHighlightConfig(analysisJob.highlightConfig)
  }, [analysisJob?.id])

  const beginAnalysis = React.useCallback(async (force: boolean) => {
    if (!selectedFolder) return
    const timeline = timelines.find((candidate) => candidate.id === selectedTimelineId)
    const assets = items.filter((item) => selectedAssetIds.has(item.id) && isEligibleAnalysisItem(item)).map((item) => ({
        id: item.id,
        resolveId: item.id,
        name: item.name,
        path: item.filePath,
        folderId: item.folderId,
        folderPath: item.folderPath,
        kind: item.kind,
        online: true,
        durationSeconds: parseMediaDuration(item.duration, item.frameRate),
        frameRate: Number(item.frameRate) || undefined,
        properties: item.properties,
      }))
    setAnalysisBusy(true)
    setError("")
    try {
      const job = await startAnalysisJob({
        folderId: selectedFolder.id,
        folderName: selectedFolder.name,
        timelineId: timeline?.id ?? "",
        timelineName: timeline?.name ?? "",
        timelineFrameRate: Number(timeline?.frameRate) || undefined,
        includeSubfolders,
        assets,
        config: { ...defaultAnalysisConfig, force },
        highlightConfig,
      })
      setAnalysisJob(job)
      updateSetting("selectedAnalysisJobId", job.id)
      setAnalysisJobs(await listAnalysisJobs())
    } catch (reason) {
      const code = reason instanceof Error ? reason.message : String(reason)
      const sequenceKey = `analysis.sequence.errors.${code}`
      const translated = t(sequenceKey)
      setError(translated === sequenceKey ? code : translated)
    } finally {
      setAnalysisBusy(false)
    }
  }, [highlightConfig, includeSubfolders, items, selectedAssetIds, selectedFolder, selectedTimelineId, t, timelines, updateSetting])

  const refreshJob = React.useCallback(async (operation: () => Promise<unknown>) => {
    if (!analysisJob) return
    setAnalysisBusy(true)
    try {
      await operation()
      const [job, jobs] = await Promise.all([
        getAnalysisJob(analysisJob.id),
        listAnalysisJobs(),
      ])
      setAnalysisJob(job)
      setAnalysisJobs(jobs)
    } catch (reason) {
      const code = reason instanceof Error ? reason.message : String(reason)
      const sequenceKey = `analysis.sequence.errors.${code}`
      const translated = t(sequenceKey)
      setError(translated === sequenceKey ? code : translated)
    } finally {
      setAnalysisBusy(false)
    }
  }, [analysisJob, t])

  const saveCurrentAnalysis = React.useCallback(async () => {
    if (!analysisJob || analysisJob.stage !== 'READY_FOR_REVIEW' || analysisJob.isSaved) return
    setAnalysisBusy(true)
    setError("")
    try {
      const job = await saveAnalysisJob(analysisJob.id)
      setAnalysisJob(job)
      setAnalysisJobs((current) => current.map((summary) => summary.id === job.id
        ? { ...summary, isSaved: true, savedAt: job.savedAt, updatedAt: job.updatedAt }
        : summary))
      updateSetting("selectedAnalysisJobId", job.id)
      toast.success(t("analysis.save.success"))
      try {
        setAnalysisJobs(await listAnalysisJobs())
      } catch (reason) {
        setHistoryError(reason instanceof Error ? reason.message : String(reason))
      }
    } catch (reason) {
      const detail = reason instanceof Error ? reason.message : String(reason)
      setError(detail)
      toast.error(t("analysis.save.error"))
    } finally {
      setAnalysisBusy(false)
    }
  }, [analysisJob, t, updateSetting])

  const deleteCurrentAnalysis = React.useCallback(async () => {
    if (!analysisJob) return
    setDeleteConfirmationOpen(false)
    setAnalysisBusy(true)
    setError("")
    try {
      await deleteAnalysisJob(analysisJob.id)
      updateSetting("selectedAnalysisJobId", "")
      await loadAnalysisHistory("")
      toast.success(t("analysis.deleteConfirmation.success"))
    } catch (reason) {
      const detail = reason instanceof Error ? reason.message : String(reason)
      setError(detail)
      toast.error(t("analysis.deleteConfirmation.error"))
    } finally {
      setAnalysisBusy(false)
    }
  }, [analysisJob, loadAnalysisHistory, t, updateSetting])

  const loadWorkspace = React.useCallback(async () => {
    setLoading(true)
    setError("")
    try {
      const [folderResponse, timelineResponse] = await Promise.all([
        getMediaPoolFolders(),
        getTimelines(),
      ])
      const persisted = useSettingsStore.getState()
      setRoot(folderResponse.root)
      setProjectName(folderResponse.projectName)
      const findFolder = (folder: MediaPoolFolder, id: string): MediaPoolFolder | null => {
        if (folder.id === id) return folder
        for (const child of folder.children) {
          const match = findFolder(child, id)
          if (match) return match
        }
        return null
      }
      setSelectedFolder((current) => {
        if (current) {
          const retained = findFolder(folderResponse.root, current.id)
          if (retained) return retained
        }
        const saved = findFolder(folderResponse.root, persisted.selectedMediaPoolFolderId)
        if (saved) return saved
        return findFolder(folderResponse.root, folderResponse.currentFolderId) ?? folderResponse.root
      })
      setTimelines(timelineResponse.timelines)
      setSelectedTimelineId((current) =>
        timelineResponse.timelines.some((timeline) => timeline.id === current)
          ? current
          : timelineResponse.timelines.some((timeline) => timeline.id === persisted.selectedTargetTimelineId)
            ? persisted.selectedTargetTimelineId
            : timelineResponse.currentTimelineId || timelineResponse.timelines[0]?.id || "",
      )
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason))
    } finally {
      setLoading(false)
    }
  }, [])

  React.useEffect(() => {
    if (!selectedFolder) return
    updateSetting("selectedMediaPoolFolderId", selectedFolder.id)
    updateSetting("selectedMediaPoolFolderName", selectedFolder.name)
  }, [selectedFolder, updateSetting])

  React.useEffect(() => {
    const timeline = timelines.find((candidate) => candidate.id === selectedTimelineId)
    if (!timeline) return
    updateSetting("selectedTargetTimelineId", timeline.id)
    updateSetting("selectedTargetTimelineName", timeline.name)
  }, [selectedTimelineId, timelines, updateSetting])

  React.useEffect(() => {
    void loadWorkspace()
  }, [loadWorkspace])

  React.useEffect(() => {
    if (!selectedFolder) return
    let cancelled = false
    setFolderLoading(true)
    setSelectedItem(null)
    getFolderContents(selectedFolder.id, includeSubfolders)
      .then((response) => {
        if (!cancelled) {
          setItems(response.items)
          setSelectedAssetIds(new Set(response.items.filter(isEligibleAnalysisItem).map((item) => item.id)))
        }
      })
      .catch((reason) => {
        if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason))
      })
      .finally(() => {
        if (!cancelled) setFolderLoading(false)
      })
    return () => { cancelled = true }
  }, [includeSubfolders, selectedFolder])

  React.useEffect(() => {
    if (!selectedFolder || !selectedTimelineId || folderLoading) {
      setValidation(null)
      return
    }
    let cancelled = false
    validateExplorerSelection(selectedFolder.id, selectedTimelineId, includeSubfolders)
      .then((result) => {
        if (!cancelled) setValidation(result)
      })
      .catch(() => {
        if (!cancelled) setValidation(null)
      })
    return () => { cancelled = true }
  }, [folderLoading, includeSubfolders, selectedFolder, selectedTimelineId])

  const visibleItems = React.useMemo(() => {
    const normalized = query.trim().toLocaleLowerCase()
    if (!normalized) return items
    return items.filter((item) =>
      `${item.name} ${item.filePath} ${item.kind}`.toLocaleLowerCase().includes(normalized),
    )
  }, [items, query])
  const eligibleItems = React.useMemo(() => items.filter(isEligibleAnalysisItem), [items])
  const selectedEligibleCount = React.useMemo(
    () => eligibleItems.filter((item) => selectedAssetIds.has(item.id)).length,
    [eligibleItems, selectedAssetIds],
  )

  const highlights = React.useMemo(() => analysisJob?.assets.flatMap((asset) =>
    (asset.results.highlights ?? []).map((candidate) => ({ candidate, assetName: asset.asset.name })),
  ).sort((left, right) => right.candidate.totalScore - left.candidate.totalScore) ?? [], [analysisJob])
  const analysisRunning = analysisJob !== null && !isAnalysisTerminal(analysisJob.stage)

  const updateHighlightWeight = (key: keyof typeof highlightConfig.weights, raw: string) => {
    const value = Number(raw)
    if (!Number.isFinite(value) || value < 0) return
    setHighlightConfig((current) => ({
      ...current,
      weights: { ...current.weights, [key]: value },
    }))
  }

  const applyBulkReview = React.useCallback((status: HighlightReviewStatus) => {
    if (!analysisJob) return
    setBulkReviewStatus(null)
    void refreshJob(() => reviewAllHighlightCandidates(analysisJob.id, status))
  }, [analysisJob, refreshJob])

  const requestBulkReview = React.useCallback((status: HighlightReviewStatus) => {
    const willOverwrite = status === 'pending'
      ? highlights.some(({ candidate }) => candidate.reviewStatus !== 'pending')
      : highlights.some(({ candidate }) => candidate.reviewStatus === (status === 'approved' ? 'rejected' : 'approved'))
    if (willOverwrite) {
      setBulkReviewStatus(status)
      return
    }
    applyBulkReview(status)
  }, [applyBulkReview, highlights])

  const overwrittenCandidateCount = bulkReviewStatus === null ? 0 : highlights.filter(({ candidate }) =>
    bulkReviewStatus === 'pending'
      ? candidate.reviewStatus !== 'pending'
      : candidate.reviewStatus === (bulkReviewStatus === 'approved' ? 'rejected' : 'approved'),
  ).length

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <header className="flex items-center gap-3 border-b px-4 py-3">
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-base font-semibold">{t("mediaExplorer.title")}</h1>
          <p className="truncate text-xs text-muted-foreground">
            {projectName || t("mediaExplorer.noProject")}
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => void loadWorkspace()} disabled={loading}>
          <RefreshCw className={cn("mr-2 size-4", loading && "animate-spin")} />
          {t("mediaExplorer.refresh")}
        </Button>
        <Button size="sm" onClick={() => void beginAnalysis(false)} disabled={analysisBusy || selectedEligibleCount === 0}>
          {t("analysis.analyzeSelection", { count: selectedEligibleCount })}
        </Button>
      </header>

      {error && (
        <div className="m-3 flex items-start gap-2 rounded-md border border-destructive/40 bg-destructive/10 p-3 text-sm text-destructive">
          <AlertCircle className="mt-0.5 size-4 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
        <div className="px-3 pt-3">
          <div className="flex flex-wrap items-end gap-2 rounded-lg border bg-card p-3">
            <div className="min-w-[280px] flex-1">
              <Label className="mb-1.5 flex items-center gap-2 text-xs text-muted-foreground">
                <History className="size-4" />
                {t("analysis.history.title")}
              </Label>
              <Select
                value={analysisJob?.id}
                disabled={historyLoading || analysisRunning || analysisJobs.length === 0}
                onValueChange={(jobId) => void selectAnalysisJob(jobId)}
              >
                <SelectTrigger>
                  <SelectValue placeholder={t(historyLoading ? "analysis.history.loading" : "analysis.history.empty")} />
                </SelectTrigger>
                <SelectContent>
                  {analysisJobs.map((job) => (
                    <SelectItem key={job.id} value={job.id}>
                      {job.folderName} · {job.timelineName} · {new Date(job.createdAt).toLocaleString(i18n.language)} · {t(`analysis.stages.${job.stage}`)} · {t(`analysis.retention.${!isAnalysisTerminal(job.stage) ? 'active' : job.isSaved ? 'saved' : 'draft'}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <Button
              size="sm"
              variant="outline"
              disabled={historyLoading || analysisRunning}
              onClick={() => void loadAnalysisHistory(analysisJob?.id)}
            >
              <RefreshCw className={cn("mr-2 size-4", historyLoading && "animate-spin")} />
              {t("analysis.history.refresh")}
            </Button>
          </div>
          {historyError && (
            <div className="mt-2 flex flex-wrap items-center gap-2 rounded-md border border-destructive/40 bg-destructive/10 p-3 text-sm text-destructive">
              <AlertCircle className="size-4 shrink-0" />
              <span className="min-w-0 flex-1">{t("analysis.history.loadError")}: {historyError}</span>
              <Button size="sm" variant="outline" onClick={() => void loadAnalysisHistory()}>
                {t("analysis.history.retry")}
              </Button>
            </div>
          )}
        </div>
        <div className="grid grid-cols-1 gap-3 p-3 md:h-[clamp(300px,45vh,560px)] md:grid-cols-[minmax(180px,0.7fr)_minmax(280px,1.3fr)_minmax(220px,1fr)]">
        <section className="flex min-h-[220px] flex-col overflow-hidden rounded-lg border bg-card">
          <div className="border-b p-3">
            <h2 className="text-sm font-semibold">{t("mediaExplorer.folders")}</h2>
            <div className="mt-2 flex items-center gap-2">
              <Checkbox
                id="include-subfolders"
                checked={includeSubfolders}
                onCheckedChange={(checked) => {
                  const value = checked === true
                  setIncludeSubfolders(value)
                  updateSetting("includeMediaPoolSubfolders", value)
                }}
              />
              <Label htmlFor="include-subfolders" className="text-xs font-normal">
                {t("mediaExplorer.includeSubfolders")}
              </Label>
            </div>
          </div>
          <div className="min-h-0 flex-1 overflow-auto p-1.5">
            {root ? (
              <FolderRow folder={root} selectedId={selectedFolder?.id ?? ""} onSelect={setSelectedFolder} />
            ) : (
              <p className="p-3 text-sm text-muted-foreground">{t("mediaExplorer.loading")}</p>
            )}
          </div>
        </section>

        <section className="flex min-h-[300px] flex-col overflow-hidden rounded-lg border bg-card">
          <div className="border-b p-3">
            <div className="flex items-center justify-between gap-2">
              <h2 className="truncate text-sm font-semibold">{selectedFolder?.name ?? t("mediaExplorer.files")}</h2>
              <Badge variant="secondary">
                {t("mediaExplorer.selectedCount", { selected: selectedEligibleCount, total: eligibleItems.length })}
              </Badge>
            </div>
            <div className="mt-2 flex items-center gap-2">
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="h-7"
                disabled={eligibleItems.length === 0 || selectedEligibleCount === eligibleItems.length}
                onClick={() => setSelectedAssetIds(new Set(eligibleItems.map((item) => item.id)))}
              >
                {t("mediaExplorer.selectAll")}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                className="h-7"
                disabled={selectedEligibleCount === 0}
                onClick={() => setSelectedAssetIds(new Set())}
              >
                {t("mediaExplorer.clearSelection")}
              </Button>
            </div>
            <div className="relative mt-2">
              <Search className="absolute left-2.5 top-2.5 size-4 text-muted-foreground" />
              <Input
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder={t("mediaExplorer.search")}
                className="h-9 pl-8"
              />
            </div>
          </div>
          <div className="min-h-0 flex-1 overflow-auto p-1.5">
            {folderLoading ? (
              <p className="p-3 text-sm text-muted-foreground">{t("mediaExplorer.loading")}</p>
            ) : visibleItems.length === 0 ? (
              <p className="p-3 text-sm text-muted-foreground">{t("mediaExplorer.emptyFolder")}</p>
            ) : visibleItems.map((item) => (
              <div
                key={item.id}
                className={cn(
                  "flex w-full items-center gap-2 rounded-md px-2 py-1 hover:bg-muted",
                  selectedItem?.id === item.id && "bg-primary/10",
                )}
              >
                <Checkbox
                  checked={selectedAssetIds.has(item.id)}
                  disabled={!isEligibleAnalysisItem(item)}
                  aria-label={t("mediaExplorer.toggleFile", { name: item.name })}
                  onCheckedChange={(checked) => setSelectedAssetIds((current) => {
                    const next = new Set(current)
                    if (checked === true) next.add(item.id)
                    else next.delete(item.id)
                    return next
                  })}
                />
                <button
                  type="button"
                  onClick={() => setSelectedItem(item)}
                  className="flex min-w-0 flex-1 items-center gap-2 py-1 text-left"
                >
                  <MediaKindIcon item={item} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm">{item.name}</span>
                    <span className="block truncate text-xs text-muted-foreground">
                      {[item.kind, item.duration, item.resolution].filter(Boolean).join(" · ")}
                    </span>
                  </span>
                  {item.offline && <Badge variant="destructive">{t("mediaExplorer.offline")}</Badge>}
                </button>
              </div>
            ))}
          </div>
          <div className="max-h-[42%] overflow-auto border-t p-3 text-xs">
            {selectedItem ? (
              <div className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
                <span className="text-muted-foreground">{t("mediaExplorer.path")}</span><span className="break-all">{selectedItem.filePath || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.folder")}</span><span>{selectedItem.folderPath || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.duration")}</span><span>{selectedItem.duration || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.frameRate")}</span><span>{selectedItem.frameRate || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.resolution")}</span><span>{selectedItem.resolution || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.codec")}</span><span>{selectedItem.codec || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.audioChannels")}</span><span>{selectedItem.audioChannels || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.dateCreated")}</span><span>{selectedItem.dateCreated || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.startTimecode")}</span><span>{selectedItem.startTimecode || "—"}</span>
                <span className="text-muted-foreground">{t("mediaExplorer.markers")}</span><span>{selectedItem.markers.length}</span>
                {Object.entries(selectedItem.metadata).map(([key, value]) => (
                  <React.Fragment key={key}>
                    <span className="text-muted-foreground">{key}</span>
                    <span className="break-all">{String(value)}</span>
                  </React.Fragment>
                ))}
              </div>
            ) : <p className="text-muted-foreground">{t("mediaExplorer.selectFile")}</p>}
          </div>
        </section>

        <section className="flex min-h-[260px] flex-col overflow-hidden rounded-lg border bg-card">
          <div className="border-b p-3">
            <h2 className="text-sm font-semibold">{t("mediaExplorer.timelines")}</h2>
          </div>
          <div className="min-h-0 flex-1 overflow-auto p-1.5">
            {timelines.length === 0 ? (
              <p className="p-3 text-sm text-muted-foreground">{t("mediaExplorer.noTimelines")}</p>
            ) : timelines.map((timeline) => (
              <button
                key={timeline.id}
                type="button"
                onClick={() => setSelectedTimelineId(timeline.id)}
                className={cn(
                  "mb-1 w-full rounded-md border p-2.5 text-left hover:bg-muted",
                  selectedTimelineId === timeline.id && "border-primary bg-primary/10",
                )}
              >
                <span className="flex items-center gap-2 text-sm font-medium">
                  <Film className="size-4" />
                  <span className="min-w-0 flex-1 truncate">{timeline.name}</span>
                  {timeline.current && <Badge variant="outline">{t("mediaExplorer.current")}</Badge>}
                </span>
                <span className="mt-1 block text-xs text-muted-foreground">
                  {timeline.frameRate} fps · {timeline.resolution || "—"} · V{timeline.tracks.video.length} A{timeline.tracks.audio.length}
                </span>
              </button>
            ))}
          </div>
          <div className="border-t p-3 text-xs">
            {validation ? (
              <div className="space-y-2">
                <div className={cn("flex items-center gap-2 font-medium", validation.valid ? "text-emerald-600" : "text-destructive") }>
                  {validation.valid ? <CheckCircle2 className="size-4" /> : <AlertCircle className="size-4" />}
                  {t(validation.valid ? "mediaExplorer.selectionValid" : "mediaExplorer.selectionInvalid")}
                </div>
                <p className="text-muted-foreground">
                  {t("mediaExplorer.eligibleCount", { eligible: validation.eligibleCount, total: validation.totalCount })}
                </p>
                {[...validation.errors, ...validation.warnings].map((code) => (
                  <p key={code} className="text-muted-foreground">• {t(`mediaExplorer.validation.${code}`)}</p>
                ))}
              </div>
            ) : <p className="text-muted-foreground">{t("mediaExplorer.selectSourceAndTimeline")}</p>}
          </div>
        </section>
        </div>
      {analysisJob && (
        <section className="m-3 mt-0 rounded-lg border bg-card p-3 text-sm">
          <div className="flex flex-wrap items-center gap-2">
            <div className="min-w-[180px] flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <p className="font-medium">{t("analysis.jobStatus")}: {t(`analysis.stages.${analysisJob.stage}`)}</p>
                <Badge variant={analysisJob.isSaved ? "default" : "secondary"}>
                  {t(`analysis.retention.${analysisRunning ? 'active' : analysisJob.isSaved ? 'saved' : 'draft'}`)}
                </Badge>
              </div>
              <Progress className="mt-2 h-2" value={analysisJob.progress} />
            </div>
            {!['READY_FOR_REVIEW', 'FAILED', 'CANCELLED'].includes(analysisJob.stage) && (
              <Button variant="outline" size="sm" disabled={analysisBusy} onClick={() => void refreshJob(() => cancelAnalysisJob(analysisJob.id))}>
                <Square className="mr-2 size-3" />{t("analysis.cancel")}
              </Button>
            )}
            {['FAILED', 'CANCELLED'].includes(analysisJob.stage) && (
              <Button variant="outline" size="sm" disabled={analysisBusy} onClick={() => void refreshJob(() => retryAnalysisJob(analysisJob.id))}>
                <RotateCcw className="mr-2 size-4" />{t("analysis.resume")}
              </Button>
            )}
            {analysisJob.stage === 'READY_FOR_REVIEW' && (
              <>
                {!analysisJob.isSaved && (
                  <Button size="sm" disabled={analysisBusy} onClick={() => void saveCurrentAnalysis()}>
                    <Save className="mr-2 size-4" />{t("analysis.save.action")}
                  </Button>
                )}
                <Button variant="outline" size="sm" disabled={analysisBusy} onClick={() => void beginAnalysis(true)}>
                  <RotateCcw className="mr-2 size-4" />{t("analysis.forceReanalysis")}
                </Button>
              </>
            )}
            {['READY_FOR_REVIEW', 'FAILED', 'CANCELLED'].includes(analysisJob.stage) && (
              <Button variant="ghost" size="sm" disabled={analysisBusy} onClick={() => setDeleteConfirmationOpen(true)}>
                <Trash2 className="mr-2 size-4" />{t("analysis.delete")}
              </Button>
            )}
          </div>
          <div className="mt-3 grid grid-cols-2 gap-2 text-xs text-muted-foreground md:grid-cols-4">
            <span>{t("analysis.summary.transcript")}: {analysisJob.assets.reduce((sum, asset) => sum + (asset.results.transcript?.spans.length ?? 0), 0)}</span>
            <span>{t("analysis.summary.shots")}: {analysisJob.assets.reduce((sum, asset) => sum + (asset.results.shots?.length ?? 0), 0)}</span>
            <span>{t("analysis.summary.audio")}: {analysisJob.assets.reduce((sum, asset) => sum + (asset.results.audio?.windows.length ?? 0), 0)}</span>
            <span>{t("analysis.summary.segments")}: {analysisJob.assets.reduce((sum, asset) => sum + (asset.results.segments?.length ?? 0), 0)}</span>
          </div>
          {analysisJob.stage === 'READY_FOR_REVIEW' && (
            <div className="mt-4 border-t pt-3">
              <div className="flex flex-wrap items-end gap-2">
                {(['text', 'audio', 'quality', 'penalties'] as const).map((weight) => (
                  <Label key={weight} className="w-24 text-xs">
                    <span className="mb-1 block text-muted-foreground">{t(`analysis.highlights.weights.${weight}`)}</span>
                    <Input
                      className="h-8"
                      type="number"
                      min="0"
                      step="0.05"
                      value={highlightConfig.weights[weight]}
                      onChange={(event) => updateHighlightWeight(weight, event.target.value)}
                    />
                  </Label>
                ))}
                <Button
                  size="sm"
                  variant="outline"
                  disabled={analysisBusy}
                  onClick={() => void refreshJob(() => rescoreAnalysisJob(analysisJob.id, highlightConfig))}
                >
                  <RotateCcw className="mr-2 size-4" />{t("analysis.highlights.rescore")}
                </Button>
              </div>
              <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
                <h3 className="font-medium">{t("analysis.highlights.title")}</h3>
                <div className="flex flex-wrap items-center gap-2">
                  <Badge variant="secondary">{highlights.length}</Badge>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={analysisBusy || highlights.length === 0}
                    onClick={() => requestBulkReview('approved')}
                  >{t("analysis.highlights.approveAll")}</Button>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={analysisBusy || highlights.length === 0}
                    onClick={() => requestBulkReview('rejected')}
                  >{t("analysis.highlights.rejectAll")}</Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={analysisBusy || highlights.length === 0}
                    onClick={() => requestBulkReview('pending')}
                  >{t("analysis.highlights.resetAll")}</Button>
                </div>
              </div>
              {highlights.length === 0 ? (
                <p className="mt-2 text-xs text-muted-foreground">{t("analysis.highlights.empty")}</p>
              ) : (
                <div className="mt-2 grid gap-2 md:grid-cols-2">
                  {highlights.map(({ candidate, assetName }) => (
                    <article
                      key={candidate.id}
                      className={cn(
                        "rounded-md border p-3",
                        candidate.reviewStatus === 'approved' && "border-emerald-500/60 bg-emerald-500/5",
                        candidate.reviewStatus === 'rejected' && "opacity-60",
                      )}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <p className="truncate text-xs font-medium">{assetName}</p>
                          <p className="text-xs text-muted-foreground">
                            {candidate.start.toFixed(2)}s–{candidate.end.toFixed(2)}s
                          </p>
                        </div>
                        <Badge>{Math.round(candidate.totalScore * 100)}</Badge>
                      </div>
                      <p className="mt-2 text-sm">{candidate.transcript}</p>
                      <p className="mt-2 text-xs text-muted-foreground">
                        {t("analysis.highlights.scoreBreakdown", {
                          text: Math.round(candidate.textScore * 100),
                          audio: Math.round(candidate.audioScore * 100),
                          quality: Math.round(candidate.qualityScore * 100),
                        })}
                      </p>
                      {candidate.reasons.length > 0 && (
                        <p className="mt-1 text-xs text-emerald-700 dark:text-emerald-400">
                          {candidate.reasons.map((code) => t(`analysis.highlights.codes.${code}`)).join(" · ")}
                        </p>
                      )}
                      {candidate.penalties.length > 0 && (
                        <p className="mt-1 text-xs text-amber-700 dark:text-amber-400">
                          {candidate.penalties.map((code) => t(`analysis.highlights.codes.${code}`)).join(" · ")}
                        </p>
                      )}
                      <div className="mt-3 flex gap-2">
                        <Button
                          size="sm"
                          variant={candidate.reviewStatus === 'approved' ? 'default' : 'outline'}
                          disabled={analysisBusy}
                          onClick={() => void refreshJob(() => reviewHighlightCandidate(analysisJob.id, candidate.id, 'approved'))}
                        >{t("analysis.highlights.approve")}</Button>
                        <Button
                          size="sm"
                          variant={candidate.reviewStatus === 'rejected' ? 'destructive' : 'outline'}
                          disabled={analysisBusy}
                          onClick={() => void refreshJob(() => reviewHighlightCandidate(analysisJob.id, candidate.id, 'rejected'))}
                        >{t("analysis.highlights.reject")}</Button>
                        {candidate.reviewStatus !== 'pending' && (
                          <Button
                            size="sm"
                            variant="ghost"
                            disabled={analysisBusy}
                            onClick={() => void refreshJob(() => reviewHighlightCandidate(analysisJob.id, candidate.id, 'pending'))}
                          >{t("analysis.highlights.reset")}</Button>
                        )}
                      </div>
                    </article>
                  ))}
                </div>
              )}
              <SequencePlannerPanel
                job={analysisJob}
                busy={analysisBusy}
                onJobOperation={refreshJob}
              />
            </div>
          )}
          {analysisJob.assets.filter((asset) => asset.errorCode).map((asset) => (
            <p key={asset.asset.id} className="mt-2 text-xs text-destructive">{asset.asset.name}: {t(`analysis.codes.${asset.errorCode}`)}</p>
          ))}
        </section>
      )}
      </div>
      <AlertDialog open={bulkReviewStatus !== null} onOpenChange={(open) => { if (!open) setBulkReviewStatus(null) }}>
        {bulkReviewStatus && (
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{t(`analysis.highlights.confirm.${bulkReviewStatus}.title`)}</AlertDialogTitle>
              <AlertDialogDescription>
                {t(`analysis.highlights.confirm.${bulkReviewStatus}.description`, { count: overwrittenCandidateCount })}
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
              <AlertDialogAction onClick={() => applyBulkReview(bulkReviewStatus)}>
                {t("analysis.highlights.confirm.action")}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        )}
      </AlertDialog>
      <AlertDialog open={deleteConfirmationOpen} onOpenChange={setDeleteConfirmationOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t(`analysis.deleteConfirmation.${analysisJob?.isSaved ? 'saved' : 'draft'}.title`)}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t(`analysis.deleteConfirmation.${analysisJob?.isSaved ? 'saved' : 'draft'}.description`)}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              className="bg-destructive text-destructive-foreground hover:bg-destructive/90"
              onClick={() => void deleteCurrentAnalysis()}
            >
              {t("analysis.deleteConfirmation.action")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
