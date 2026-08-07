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
  RefreshCw,
  Search,
} from "lucide-react"
import { useTranslation } from "react-i18next"

import {
  getFolderContents,
  getMediaPoolFolders,
  getTimelines,
  validateExplorerSelection,
} from "@/api/resolve-api"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { cn } from "@/lib/utils"
import { useSettingsStore } from "@/stores/settings-store"
import type {
  ExplorerValidation,
  MediaPoolFolder,
  MediaPoolItem,
  ResolveTimeline,
} from "@/types"

interface MediaPoolExplorerProps {
  onBack: () => void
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

export function MediaPoolExplorer({ onBack }: MediaPoolExplorerProps) {
  const { t } = useTranslation()
  const savedIncludeSubfolders = useSettingsStore((state) => state.includeMediaPoolSubfolders)
  const updateSetting = useSettingsStore((state) => state.updateSetting)
  const [root, setRoot] = React.useState<MediaPoolFolder | null>(null)
  const [projectName, setProjectName] = React.useState("")
  const [selectedFolder, setSelectedFolder] = React.useState<MediaPoolFolder | null>(null)
  const [selectedTimelineId, setSelectedTimelineId] = React.useState("")
  const [timelines, setTimelines] = React.useState<ResolveTimeline[]>([])
  const [items, setItems] = React.useState<MediaPoolItem[]>([])
  const [selectedItem, setSelectedItem] = React.useState<MediaPoolItem | null>(null)
  const [includeSubfolders, setIncludeSubfolders] = React.useState(savedIncludeSubfolders)
  const [query, setQuery] = React.useState("")
  const [validation, setValidation] = React.useState<ExplorerValidation | null>(null)
  const [loading, setLoading] = React.useState(true)
  const [folderLoading, setFolderLoading] = React.useState(false)
  const [error, setError] = React.useState("")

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
        if (!cancelled) setItems(response.items)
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

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <header className="flex items-center gap-3 border-b px-4 py-3">
        <Button variant="ghost" size="sm" onClick={onBack}>{t("navigation.subtitles")}</Button>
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
      </header>

      {error && (
        <div className="m-3 flex items-start gap-2 rounded-md border border-destructive/40 bg-destructive/10 p-3 text-sm text-destructive">
          <AlertCircle className="mt-0.5 size-4 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      <div className="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-auto p-3 md:grid-cols-[minmax(180px,0.7fr)_minmax(280px,1.3fr)_minmax(220px,1fr)]">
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
              <Badge variant="secondary">{items.length}</Badge>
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
              <button
                key={item.id}
                type="button"
                onClick={() => setSelectedItem(item)}
                className={cn(
                  "flex w-full items-center gap-2 rounded-md px-2 py-2 text-left hover:bg-muted",
                  selectedItem?.id === item.id && "bg-primary/10",
                )}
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
    </div>
  )
}
