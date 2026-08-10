import * as React from "react"
import {
  ArrowDown,
  ArrowUp,
  Copy,
  FileJson,
  Lock,
  RefreshCw,
  Save,
  Send,
  ShieldCheck,
  Trash2,
  Unlock,
} from "lucide-react"
import { useTranslation } from "react-i18next"

import {
  deleteArchetype,
  duplicateArchetype,
  exportArchetype,
  generateSequencePlan,
  importArchetype,
  listArchetypes,
  preflightSequenceTimeline,
  publishSequenceTimeline,
  replaceSequenceItem,
  saveArchetype,
  updateSequencePlan,
} from "@/api/analysis-api"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Textarea } from "@/components/ui/textarea"
import { cn } from "@/lib/utils"
import type {
  AnalysisJob,
  ArchetypeDefinition,
  AspectRatio,
  NarrativeRole,
  SequenceItem,
  SequencePlan,
  TimelinePreflight,
  TimelineWriteMode,
  TimelineWriteReceipt,
} from "@/types"

const roles: NarrativeRole[] = [
  "hook",
  "context",
  "problem",
  "position",
  "proposal",
  "evidence",
  "commitment",
  "benefit",
  "impact",
  "invitation",
  "call_to_action",
  "closing",
]

function builtInNameKey(id: string) {
  return id.replace("builtin.", "")
}

function reasonTranslationKey(reason: string) {
  if (reason.endsWith("_signal") || reason.endsWith("_punctuation") || reason.endsWith("_fallback")) {
    return "semanticSignal"
  }
  if (reason === "sequence_reason_approved_priority") return "approvedPriority"
  if (reason === "sequence_reason_pending_fill") return "pendingFill"
  if (reason === "sequence_reason_duration_fit") return "durationFit"
  if (reason === "sequence_reason_source_diversity") return "sourceDiversity"
  if (reason === "sequence_reason_related_role") return "relatedRole"
  if (reason === "sequence_reason_locked_preserved") return "lockedPreserved"
  return "manualReplacement"
}

function displayName(
  definition: ArchetypeDefinition,
  translate: (key: string, options?: Record<string, unknown>) => string,
) {
  return definition.builtIn
    ? translate(`analysis.sequence.archetypes.${builtInNameKey(definition.id)}`)
    : definition.name
}

interface SequencePlannerPanelProps {
  job: AnalysisJob
  busy: boolean
  onJobOperation: (operation: () => Promise<AnalysisJob>) => Promise<void>
}

export function SequencePlannerPanel({ job, busy, onJobOperation }: SequencePlannerPanelProps) {
  const { t } = useTranslation()
  const [archetypes, setArchetypes] = React.useState<ArchetypeDefinition[]>([])
  const [selectedId, setSelectedId] = React.useState(job.archetypeSelection?.archetypeId ?? "")
  const [duration, setDuration] = React.useState(job.archetypeSelection?.targetDurationSeconds ?? 60)
  const [format, setFormat] = React.useState<AspectRatio>(job.archetypeSelection?.format ?? "16:9")
  const [jsonEditor, setJsonEditor] = React.useState("")
  const [duplicateName, setDuplicateName] = React.useState("")
  const [libraryBusy, setLibraryBusy] = React.useState(false)
  const [message, setMessage] = React.useState("")
  const [timelineName, setTimelineName] = React.useState(() =>
    t("analysis.sequence.publish.defaultName", { name: job.folderName }),
  )
  const [writeMode, setWriteMode] = React.useState<TimelineWriteMode>("NEW")
  const [preflight, setPreflight] = React.useState<TimelinePreflight | null>(null)
  const [receipt, setReceipt] = React.useState<TimelineWriteReceipt | null>(null)
  const [publishBusy, setPublishBusy] = React.useState(false)
  const [publishError, setPublishError] = React.useState("")

  const reloadArchetypes = React.useCallback(async (preferredId?: string) => {
    setLibraryBusy(true)
    setMessage("")
    try {
      const definitions = await listArchetypes()
      setArchetypes(definitions)
      setSelectedId((current) => {
        const preferred = preferredId ?? current ?? job.archetypeSelection?.archetypeId
        return definitions.some((definition) => definition.id === preferred)
          ? preferred!
          : definitions[0]?.id ?? ""
      })
    } catch (reason) {
      setMessage(t("analysis.sequence.libraryError", { code: String(reason) }))
    } finally {
      setLibraryBusy(false)
    }
  }, [job.archetypeSelection?.archetypeId, t])

  React.useEffect(() => {
    void reloadArchetypes(job.archetypeSelection?.archetypeId)
  }, [reloadArchetypes])

  const selected = React.useMemo(
    () => archetypes.find((definition) => definition.id === selectedId),
    [archetypes, selectedId],
  )

  React.useEffect(() => {
    if (!selected) return
    const persisted = job.archetypeSelection?.archetypeId === selected.id
      ? job.archetypeSelection
      : undefined
    setDuration(persisted?.targetDurationSeconds ?? selected.targetDurationSeconds)
    setFormat(persisted?.format ?? selected.defaultFormat)
    setJsonEditor(JSON.stringify(selected, null, 2))
    setDuplicateName(t("analysis.sequence.duplicateName", {
      name: displayName(selected, t),
    }))
  }, [job.archetypeSelection, selected, t])

  const runLibraryOperation = React.useCallback(async (
    operation: () => Promise<ArchetypeDefinition>,
    successKey: string,
  ) => {
    setLibraryBusy(true)
    setMessage("")
    try {
      const definition = await operation()
      await reloadArchetypes(definition.id)
      setMessage(t(successKey))
    } catch (reason) {
      setMessage(t("analysis.sequence.libraryError", { code: String(reason) }))
    } finally {
      setLibraryBusy(false)
    }
  }, [reloadArchetypes, t])

  const saveEditor = React.useCallback(() => {
    let definition: ArchetypeDefinition
    try {
      definition = JSON.parse(jsonEditor) as ArchetypeDefinition
    } catch {
      setMessage(t("analysis.sequence.invalidJson"))
      return
    }
    void runLibraryOperation(() => saveArchetype(definition), "analysis.sequence.saved")
  }, [jsonEditor, runLibraryOperation, t])

  const importEditor = React.useCallback(() => {
    void runLibraryOperation(() => importArchetype(jsonEditor), "analysis.sequence.imported")
  }, [jsonEditor, runLibraryOperation])

  const exportEditor = React.useCallback(async () => {
    if (!selected) return
    setLibraryBusy(true)
    setMessage("")
    try {
      setJsonEditor(await exportArchetype(selected.id))
      setMessage(t("analysis.sequence.exported"))
    } catch (reason) {
      setMessage(t("analysis.sequence.libraryError", { code: String(reason) }))
    } finally {
      setLibraryBusy(false)
    }
  }, [selected, t])

  const removeArchetype = React.useCallback(async () => {
    if (!selected || selected.builtIn) return
    setLibraryBusy(true)
    setMessage("")
    try {
      await deleteArchetype(selected.id)
      await reloadArchetypes()
      setMessage(t("analysis.sequence.deleted"))
    } catch (reason) {
      setMessage(t("analysis.sequence.libraryError", { code: String(reason) }))
    } finally {
      setLibraryBusy(false)
    }
  }, [reloadArchetypes, selected, t])

  const updateItems = React.useCallback((mutate: (items: SequenceItem[]) => SequenceItem[]) => {
    if (!job.sequencePlan) return
    const items = mutate(job.sequencePlan.items.map((item) => ({ ...item })))
      .map((item, order) => ({ ...item, order, manualState: "modified" as const }))
    const plan: SequencePlan = { ...job.sequencePlan, items }
    void onJobOperation(() => updateSequencePlan(job.id, plan))
  }, [job.id, job.sequencePlan, onJobOperation])

  const candidateText = React.useMemo(() => new Map(
    job.assets.flatMap((asset) => asset.results.highlights ?? [])
      .map((candidate) => [candidate.id, candidate.transcript]),
  ), [job.assets])

  const plan = job.sequencePlan
  const timelineFrameRate = job.timelineFrameRate ??
    job.assets.find((asset) => asset.asset.frameRate)?.asset.frameRate ?? 30
  const minimumDuration = selected
    ? Math.ceil(selected.targetDurationSeconds * (1 - selected.durationTolerance))
    : 10
  const maximumDuration = selected
    ? Math.floor(selected.targetDurationSeconds * (1 + selected.durationTolerance))
    : 600

  React.useEffect(() => {
    setPreflight(null)
    setReceipt(null)
  }, [job.id, plan?.revision, timelineName, writeMode])

  const runPreflight = React.useCallback(async () => {
    if (!plan) return
    setPublishBusy(true)
    setPublishError("")
    setReceipt(null)
    try {
      setPreflight(await preflightSequenceTimeline(job.id, {
        timelineName: timelineName.trim(),
        mode: writeMode,
        sourceTimelineId: writeMode === "DUPLICATE" ? job.timelineId : undefined,
        timelineFrameRate,
      }))
    } catch (reason) {
      setPreflight(null)
      setPublishError(String(reason))
    } finally {
      setPublishBusy(false)
    }
  }, [job.id, job.timelineId, plan, timelineFrameRate, timelineName, writeMode])

  const publishTimeline = React.useCallback(async () => {
    if (!preflight) return
    setPublishBusy(true)
    setPublishError("")
    try {
      setReceipt(await publishSequenceTimeline(job.id, preflight))
      setPreflight(null)
    } catch (reason) {
      setPublishError(String(reason))
    } finally {
      setPublishBusy(false)
    }
  }, [job.id, preflight])

  return (
    <div className="mt-4 border-t pt-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="font-medium">{t("analysis.sequence.title")}</h3>
          <p className="text-xs text-muted-foreground">{t("analysis.sequence.description")}</p>
        </div>
        {plan && (
          <Badge variant={plan.complete ? "default" : "secondary"}>
            {t(plan.complete ? "analysis.sequence.complete" : "analysis.sequence.incomplete")}
          </Badge>
        )}
      </div>

      <div className="mt-3 grid gap-2 md:grid-cols-[minmax(220px,1fr)_110px_110px_auto]">
        <Label className="text-xs">
          <span className="mb-1 block text-muted-foreground">{t("analysis.sequence.archetype")}</span>
          <Select value={selectedId} onValueChange={setSelectedId} disabled={busy || libraryBusy}>
            <SelectTrigger><SelectValue placeholder={t("analysis.sequence.selectArchetype")} /></SelectTrigger>
            <SelectContent>
              {archetypes.map((definition) => (
                <SelectItem key={definition.id} value={definition.id}>
                  {displayName(definition, t)} · {t(definition.builtIn
                    ? "analysis.sequence.builtIn"
                    : "analysis.sequence.custom")}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Label>
        <Label className="text-xs">
          <span className="mb-1 block text-muted-foreground">{t("analysis.sequence.duration")}</span>
          <Input
            type="number"
            min={minimumDuration}
            max={maximumDuration}
            value={duration}
            disabled={!selected || busy}
            onChange={(event) => setDuration(Number(event.target.value))}
          />
        </Label>
        <Label className="text-xs">
          <span className="mb-1 block text-muted-foreground">{t("analysis.sequence.format")}</span>
          <Select value={format} onValueChange={(value) => setFormat(value as AspectRatio)} disabled={!selected || busy}>
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              {selected?.supportedFormats.map((ratio) => <SelectItem key={ratio} value={ratio}>{ratio}</SelectItem>)}
            </SelectContent>
          </Select>
        </Label>
        <Button
          className="self-end"
          disabled={!selected || busy || duration < minimumDuration || duration > maximumDuration}
          onClick={() => selected && void onJobOperation(() => generateSequencePlan(job.id, {
            archetypeId: selected.id,
            targetDurationSeconds: duration,
            format,
          }))}
        >
          <RefreshCw className="mr-2 size-4" />
          {t(plan ? "analysis.sequence.regenerate" : "analysis.sequence.generate")}
        </Button>
      </div>

      <details className="mt-3 rounded-md border p-3">
        <summary className="cursor-pointer text-xs font-medium">{t("analysis.sequence.jsonEditor")}</summary>
        <Textarea
          className="mt-3 min-h-56 font-mono text-xs"
          value={jsonEditor}
          onChange={(event) => setJsonEditor(event.target.value)}
          aria-label={t("analysis.sequence.jsonEditor")}
        />
        <div className="mt-2 flex flex-wrap items-end gap-2">
          <Label className="min-w-52 flex-1 text-xs">
            <span className="mb-1 block text-muted-foreground">{t("analysis.sequence.duplicateLabel")}</span>
            <Input value={duplicateName} onChange={(event) => setDuplicateName(event.target.value)} />
          </Label>
          <Button
            size="sm"
            variant="outline"
            disabled={!selected || libraryBusy || !duplicateName.trim()}
            onClick={() => selected && void runLibraryOperation(
              () => duplicateArchetype(selected.id, duplicateName),
              "analysis.sequence.duplicated",
            )}
          >
            <Copy className="mr-2 size-4" />{t("analysis.sequence.duplicate")}
          </Button>
          <Button size="sm" variant="outline" disabled={!selected || libraryBusy} onClick={() => void exportEditor()}>
            <FileJson className="mr-2 size-4" />{t("analysis.sequence.export")}
          </Button>
          <Button size="sm" variant="outline" disabled={libraryBusy || !jsonEditor.trim()} onClick={importEditor}>
            {t("analysis.sequence.import")}
          </Button>
          <Button size="sm" disabled={!selected || selected.builtIn || libraryBusy} onClick={saveEditor}>
            <Save className="mr-2 size-4" />{t("analysis.sequence.saveJson")}
          </Button>
          <Button
            size="sm"
            variant="destructive"
            disabled={!selected || selected.builtIn || libraryBusy}
            onClick={() => void removeArchetype()}
          >
            <Trash2 className="mr-2 size-4" />{t("analysis.sequence.deleteArchetype")}
          </Button>
        </div>
        {selected?.builtIn && <p className="mt-2 text-xs text-muted-foreground">{t("analysis.sequence.readOnlyHelp")}</p>}
        {message && <p className="mt-2 text-xs text-muted-foreground">{message}</p>}
      </details>

      {plan && (
        <div className="mt-3">
          <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
            <span>{t("analysis.sequence.durationSummary", {
              actual: plan.totalDurationSeconds.toFixed(1),
              target: plan.targetDurationSeconds,
            })}</span>
            <span>·</span>
            <span>{plan.format}</span>
            <span>·</span>
            <span>{t("analysis.sequence.revision", { revision: plan.revision })}</span>
          </div>
          {plan.warnings.length > 0 && (
            <div className="mt-2 rounded-md border border-amber-500/40 bg-amber-500/5 p-2 text-xs text-amber-800 dark:text-amber-300">
              {plan.warnings.map((warning, index) => (
                <p key={`${warning.code}-${warning.slotId ?? index}`}>
                  {t(`analysis.sequence.warnings.${warning.code}`, { slot: warning.slotId ?? "" })}
                </p>
              ))}
            </div>
          )}
          <div className="mt-2 space-y-2">
            {plan.items.length === 0 ? (
              <p className="text-xs text-muted-foreground">{t("analysis.sequence.empty")}</p>
            ) : plan.items.map((item, index) => (
              <article key={item.id} className={cn("rounded-md border p-3", item.locked && "border-primary/50 bg-primary/5")}>
                <div className="flex flex-wrap items-start gap-2">
                  <div className="min-w-0 flex-1">
                    <p className="text-xs font-medium">
                      {index + 1}. {t(`analysis.sequence.roles.${item.role}`)} · {item.start.toFixed(2)}s–{item.end.toFixed(2)}s
                    </p>
                    <p className="mt-1 text-sm">{candidateText.get(item.candidateId) ?? item.candidateId}</p>
                    <p className="mt-1 text-xs text-muted-foreground">
                      {Array.from(new Set(item.reasons.map(reasonTranslationKey)))
                        .map((reason) => t(`analysis.sequence.reasons.${reason}`)).join(" · ")}
                    </p>
                  </div>
                  <Badge variant="secondary">{Math.round(item.score * 100)}</Badge>
                </div>
                <div className="mt-2 flex flex-wrap items-center gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    aria-label={t("analysis.sequence.moveUp")}
                    disabled={busy || index === 0}
                    onClick={() => updateItems((items) => {
                      [items[index - 1], items[index]] = [items[index], items[index - 1]]
                      return items
                    })}
                  ><ArrowUp className="size-4" /></Button>
                  <Button
                    size="sm"
                    variant="outline"
                    aria-label={t("analysis.sequence.moveDown")}
                    disabled={busy || index + 1 === plan.items.length}
                    onClick={() => updateItems((items) => {
                      [items[index], items[index + 1]] = [items[index + 1], items[index]]
                      return items
                    })}
                  ><ArrowDown className="size-4" /></Button>
                  <Select
                    value={item.role}
                    disabled={busy || item.locked}
                    onValueChange={(role) => updateItems((items) => items.map((candidate) => candidate.id === item.id
                      ? { ...candidate, role: role as NarrativeRole }
                      : candidate))}
                  >
                    <SelectTrigger className="h-8 w-44"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      {roles.map((role) => <SelectItem key={role} value={role}>{t(`analysis.sequence.roles.${role}`)}</SelectItem>)}
                    </SelectContent>
                  </Select>
                  <Button
                    size="sm"
                    variant={item.locked ? "default" : "outline"}
                    disabled={busy}
                    onClick={() => updateItems((items) => items.map((candidate) => candidate.id === item.id
                      ? { ...candidate, locked: !candidate.locked }
                      : candidate))}
                  >
                    {item.locked ? <Lock className="mr-2 size-4" /> : <Unlock className="mr-2 size-4" />}
                    {t(item.locked ? "analysis.sequence.unlock" : "analysis.sequence.lock")}
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy || item.locked}
                    onClick={() => void onJobOperation(() => replaceSequenceItem(job.id, item.id))}
                  >{t("analysis.sequence.replace")}</Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={busy || item.locked}
                    onClick={() => updateItems((items) => items.filter((candidate) => candidate.id !== item.id))}
                  >
                    <Trash2 className="mr-2 size-4" />{t("analysis.sequence.remove")}
                  </Button>
                </div>
              </article>
            ))}
          </div>
        </div>
      )}
      {plan && (
        <section className="mt-4 rounded-lg border border-primary/20 bg-primary/[0.03] p-3">
          <div className="flex items-start gap-2">
            <Send className="mt-0.5 size-4 text-primary" />
            <div>
              <h4 className="text-sm font-medium">{t("analysis.sequence.publish.title")}</h4>
              <p className="text-xs text-muted-foreground">{t("analysis.sequence.publish.description")}</p>
            </div>
          </div>
          <div className="mt-3 grid gap-2 md:grid-cols-[minmax(220px,1fr)_180px_auto]">
            <Label className="text-xs">
              <span className="mb-1 block text-muted-foreground">{t("analysis.sequence.publish.name")}</span>
              <Input
                value={timelineName}
                disabled={publishBusy}
                onChange={(event) => setTimelineName(event.target.value)}
              />
            </Label>
            <Label className="text-xs">
              <span className="mb-1 block text-muted-foreground">{t("analysis.sequence.publish.mode")}</span>
              <Select value={writeMode} onValueChange={(value) => setWriteMode(value as TimelineWriteMode)} disabled={publishBusy}>
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="NEW">{t("analysis.sequence.publish.newTimeline")}</SelectItem>
                  {job.timelineId && <SelectItem value="DUPLICATE">{t("analysis.sequence.publish.duplicateTimeline")}</SelectItem>}
                </SelectContent>
              </Select>
            </Label>
            <Button
              className="self-end"
              variant="outline"
              disabled={publishBusy || !timelineName.trim() || plan.items.length === 0}
              onClick={() => void runPreflight()}
            >
              <ShieldCheck className="mr-2 size-4" />{t("analysis.sequence.publish.preflight")}
            </Button>
          </div>
          {preflight && (
            <div className="mt-3 rounded-md border bg-background p-3 text-xs">
              <p className="font-medium">{t("analysis.sequence.publish.preflightReady", {
                clips: preflight.clips.length,
                seconds: (preflight.totalFrames / preflight.timelineFrameRate).toFixed(1),
              })}</p>
              {preflight.warnings.map((warning) => (
                <p key={warning} className="mt-1 text-amber-700 dark:text-amber-300">
                  {t(`analysis.sequence.publish.warnings.${warning}`)}
                </p>
              ))}
              <div className="mt-3 flex justify-end">
                <Button disabled={publishBusy} onClick={() => void publishTimeline()}>
                  <Send className="mr-2 size-4" />{t("analysis.sequence.publish.confirm")}
                </Button>
              </div>
            </div>
          )}
          {receipt && (
            <div className={cn(
              "mt-3 rounded-md border p-3 text-xs",
              receipt.status === "COMPLETED"
                ? "border-emerald-500/40 bg-emerald-500/5 text-emerald-800 dark:text-emerald-300"
                : "border-amber-500/40 bg-amber-500/5 text-amber-800 dark:text-amber-300",
            )}>
              <p className="font-medium">{t(`analysis.sequence.publish.receipt.${receipt.status.toLowerCase()}`, {
                name: receipt.timelineName,
                appended: receipt.appendedItems,
                expected: receipt.expectedItems,
              })}</p>
              {receipt.detail && <p className="mt-1 break-all opacity-80">{receipt.detail}</p>}
            </div>
          )}
          {publishError && (
            <p className="mt-3 break-all rounded-md border border-destructive/40 bg-destructive/10 p-3 text-xs text-destructive">
              {t("analysis.sequence.publish.error")}: {publishError}
            </p>
          )}
        </section>
      )}
    </div>
  )
}
