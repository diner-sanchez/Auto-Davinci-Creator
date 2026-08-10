import * as React from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { useMediaQuery } from "@/hooks/use-media-query";
import { useModels } from "@/contexts/ModelsContext";
import { useProgress } from "@/contexts/ProgressContext";
import { useSubtitleDocument } from "@/contexts/SubtitleDocumentContext";
import { useShallow } from "zustand/react/shallow";
import { useSettingsStore } from "@/stores/settings-store";
import { useResolve } from "@/contexts/ResolveContext";
import { useErrorDialog } from "@/contexts/ErrorDialogContext";
import { ResolveApiError } from "@/api/resolve-api";
import SubSlateCard from "@/components/ui/SubSlateCard";
import type { TranscriptionOptions, EnsureModelsRequest, EnsureModelsResponse } from "@/types";
import { getActiveCensorWords } from "@/censor/merge";
import { TranscriptionPanelView } from "./transcription-panel-view";
import { describeError } from "./utils";

interface TranscriptionPanelProps {
  onViewSubtitles?: () => void;
  onOpenMediaExplorer?: () => void;
  onTranscriptCreated?: () => void | Promise<void>;
  isSubtitleViewerOpen?: boolean;
}

export function TranscriptionPanel({
  onViewSubtitles,
  onOpenMediaExplorer,
  onTranscriptCreated,
  isSubtitleViewerOpen = false,
}: TranscriptionPanelProps = {}) {
  const {
    subtitles,
    speakers,
    processTranscriptionResults,
    exportSubtitlesAs,
  } = useSubtitleDocument();
  const {
    selectedInputTracks,
    model,
    language,
    translate,
    targetLanguage,
    enableDTW,
    enableForcedAlignment,
    enableGpu,
    enableDiarize,
    maxSpeakers,
    textDensity,
    maxLinesPerSubtitle,
    customMaxCharsPerLine,
    textCase,
    removePunctuation,
    enableCensor,
    customPrompt,
    transcriptionsCompleted,
    subSlateMilestoneShown,
  } = useSettingsStore(
    useShallow((s) => ({
      selectedInputTracks: s.selectedInputTracks,
      model: s.model,
      language: s.language,
      translate: s.translate,
      targetLanguage: s.targetLanguage,
      enableDTW: s.enableDTW,
      enableForcedAlignment: s.enableForcedAlignment,
      enableGpu: s.enableGpu,
      enableDiarize: s.enableDiarize,
      maxSpeakers: s.maxSpeakers,
      textDensity: s.textDensity,
      maxLinesPerSubtitle: s.maxLinesPerSubtitle,
      customMaxCharsPerLine: s.customMaxCharsPerLine,
      textCase: s.textCase,
      removePunctuation: s.removePunctuation,
      enableCensor: s.enableCensor,
      customPrompt: s.customPrompt,
      transcriptionsCompleted: s.transcriptionsCompleted,
      subSlateMilestoneShown: s.subSlateMilestoneShown,
    })),
  );
  const updateSetting = useSettingsStore((s) => s.updateSetting);
  const { modelsState, checkDownloadedModels } = useModels();
  const {
    timelineInfo,
    refresh: refreshAudioTracks,
    cancelExport,
    isExporting,
    exportProgress,
    setIsExporting,
    setExportProgress,
    cancelRequestedRef,
    getSourceAudio,
  } = useResolve();
  const {
    processingSteps,
    clearProgressSteps,
    completeAllProgressSteps,
    cancelAllProgressSteps,
    updateProgressStep,
    setupEventListeners,
  } = useProgress();
  const { showError } = useErrorDialog();
  const { t: tErr } = useTranslation();

  const [isProcessing, setIsProcessing] = React.useState(false);
  const [, setTranscriptionProgress] = React.useState(0);
  const [, setLabeledProgress] = React.useState<{
    progress: number;
    type?: string;
    label?: string;
  } | null>(null);
  const [openModelSelector, setOpenModelSelector] = React.useState(false);
  const [showSubSlate, setShowSubSlate] = React.useState(false);
  const isSmallScreen = useMediaQuery("(max-width: 640px)");
  const progressContainerRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    if (processingSteps.length > 0 && progressContainerRef.current) {
      progressContainerRef.current.scrollTop = 0;
    }
  }, [processingSteps]);

  const willUseForcedAlignment = enableForcedAlignment && !translate;

  React.useEffect(() => {
    const cleanup = setupEventListeners({
      targetLanguage,
      language,
      enableForcedAlignment: willUseForcedAlignment,
      enableDiarize,
    });

    return cleanup;
  }, [
    setupEventListeners,
    targetLanguage,
    language,
    willUseForcedAlignment,
    enableDiarize,
  ]);

  React.useEffect(() => {
    if (isExporting) {
      updateProgressStep({
        progress: exportProgress,
        type: "Prepare",
        label: "progressSteps.prepare.export",
      });
    }
  }, [
    isExporting,
    exportProgress,
    updateProgressStep,
  ]);

  const handleExportToFile = async () => {
    try {
      await exportSubtitlesAs("srt", subtitles, speakers);
    } catch (error) {
      console.error("Export failed:", error);
    }
  };

  const handleStartNewTranscription = React.useCallback(async () => {
    clearProgressSteps();
    setIsProcessing(false);
    setTranscriptionProgress(0);
    setIsExporting(false);
    setExportProgress(0);
    setLabeledProgress(null);
    cancelRequestedRef.current = false;
    await refreshAudioTracks();
  }, [
    cancelRequestedRef,
    clearProgressSteps,
    refreshAudioTracks,
    setExportProgress,
    setIsExporting,
  ]);

  const handleStartTranscription = async () => {
    if (!timelineInfo.timelineId) {
      console.error("No timeline selected");
      return;
    }

    cancelRequestedRef.current = false;
    if (translate && language !== "auto" && language === targetLanguage) {
      showError({
        title: tErr("errorDialog.sameLanguageSourceAndTarget.title", "Source and target language are the same"),
        message: tErr("errorDialog.sameLanguageSourceAndTarget.message", "Please choose a different source or target language before translating."),
      });
      return;
    }

    setIsProcessing(true);
    setTranscriptionProgress(0);
    clearProgressSteps();

    setupEventListeners({
      targetLanguage,
      language,
      enableForcedAlignment: willUseForcedAlignment,
      enableDiarize,
    });

    try {
      const ensureModelsRequest: EnsureModelsRequest = {
        model: modelsState[model].value,
        enable_vad: true,
        enable_diarize: enableDiarize,
        enable_forced_alignment: willUseForcedAlignment,
      };

      const [audioInfo, modelPaths] = await Promise.all([
        getSourceAudio(selectedInputTracks),
        invoke<EnsureModelsResponse>("ensure_models", { request: ensureModelsRequest }),
      ]);

      if (!audioInfo) {
        // `getSourceAudio` returns null only on user-initiated cancellation.
        // Silently clean up without showing an error dialog.
        console.log("Audio source unavailable (cancelled or missing)");
        return;
      }

      const options: TranscriptionOptions = {
        audioPath: audioInfo.path,
        offset: Math.round(audioInfo.offset * 1000) / 1000,
        model: modelsState[model].value,
        lang: language,
        translate,
        targetLanguage,
        enableDtw: enableDTW,
        enableForcedAlignment: willUseForcedAlignment,
        enableGpu,
        enableDiarize,
        maxSpeakers:
          typeof maxSpeakers === "number" && !isNaN(maxSpeakers)
            ? Math.floor(maxSpeakers) || null
            : null,
        density: textDensity,
        maxLines: Math.max(1, Math.floor(maxLinesPerSubtitle ?? 1)),
        customMaxCharsPerLine:
          textDensity === "custom"
            ? Math.max(1, Math.floor(customMaxCharsPerLine ?? 1))
            : undefined,
        textCase,
        removePunctuation,
        censoredWords: enableCensor ? getActiveCensorWords(useSettingsStore.getState()) : [],
        customPrompt: customPrompt.trim() || undefined,
        asrModelPath: modelPaths.asr_model_path,
        vadModelPath: modelPaths.vad_model_path,
        diarizeSegmentPath: modelPaths.diarize_segment_path,
        diarizeEmbeddingPath: modelPaths.diarize_embedding_path,
        alignerModelDir: modelPaths.aligner_dir,
      };

      const transcript = await invoke("transcribe_audio", { options });

      completeAllProgressSteps();

      await processTranscriptionResults(
        transcript as any,
        useSettingsStore.getState(),
        null,
        timelineInfo.timelineId,
      );
      await onTranscriptCreated?.();
      onViewSubtitles?.();

      const nextCount = (transcriptionsCompleted ?? 0) + 1;
      updateSetting("transcriptionsCompleted", nextCount);
      if (nextCount >= 10 && !subSlateMilestoneShown) {
        setShowSubSlate(true);
      }
    } catch (error) {
      console.error("Transcription failed:", error);

      // User-initiated cancellation is a normal path, not an error.
      const isCancellation =
        (error instanceof Error && /cancell?ed/i.test(error.message)) ||
        (typeof error === "string" && /cancell?ed/i.test(error));
      if (isCancellation) {
        return;
      }

      // End the run explicitly. Nothing else does, and a run that is neither
      // complete nor cancelled leaves the stepper mid-flight and pins the right
      // panel to a draft transcript that will never finish.
      cancelAllProgressSteps();

      // Distinguish export-stage failures (thrown by `getSourceAudio` via
      // `exportAudio`) from transcription-stage failures so the dialog title
      // accurately reflects where things went wrong.
      const isExportFailure =
        error instanceof ResolveApiError &&
        (error.func === "ExportAudio" || error.func === "GetExportProgress");

      const fallbackTitle = isExportFailure
        ? tErr("errorDialog.exportFailed", "Audio export failed")
        : tErr("errorDialog.transcriptionFailed", "Transcription failed");

      const { title, message, detail } = describeError(error, fallbackTitle);
      showError({ title, message, detail });
    } finally {
      setIsProcessing(false);
      setTranscriptionProgress(0);
      setIsExporting(false);
      setExportProgress(0);
      setLabeledProgress(null);
      await checkDownloadedModels();
    }
  };

  const handleCancelTranscription = async () => {
    console.log("Cancelling process...");
    cancelRequestedRef.current = true;

    try {
      if (isProcessing) {
        await invoke("cancel_transcription");
        console.log("Transcription cancellation request sent to backend");
      }

      if (isExporting && !isProcessing) {
        const cancelResult = await cancelExport();
        console.log("Export cancellation result:", cancelResult);
      }

      cancelAllProgressSteps();
      setIsProcessing(false);
      setTranscriptionProgress(0);
      setIsExporting(false);
      setExportProgress(0);
      setLabeledProgress(null);
    } catch (error) {
      console.error("Failed to cancel process:", error);
      setIsProcessing(false);
      setTranscriptionProgress(0);
      setIsExporting(false);
      setExportProgress(0);
      setLabeledProgress(null);
    } finally {
      cancelRequestedRef.current = true;
    }
  };

  return (
    <>
      <div className="h-full flex flex-col">
        <div className="flex-1 min-h-0">
          <TranscriptionPanelView
            modelsState={modelsState}
            selectedModelIndex={model}
            selectedLanguage={language}
            onSelectModel={(modelIndex) => {
              updateSetting("model", modelIndex);
            }}
            downloadingModel={null}
            downloadProgress={0}
            openModelSelector={openModelSelector}
            onOpenModelSelectorChange={setOpenModelSelector}
            isSmallScreen={isSmallScreen}
            processingSteps={processingSteps}
            progressContainerRef={progressContainerRef}
            onExportToFile={handleExportToFile}
            onViewSubtitles={onViewSubtitles}
            onOpenMediaExplorer={onOpenMediaExplorer}
            isSubtitleViewerOpen={isSubtitleViewerOpen}
            timelineInfo={timelineInfo}
            onStart={handleStartTranscription}
            onCancel={handleCancelTranscription}
            onStartNewTranscription={handleStartNewTranscription}
            onRefreshAudioTracks={refreshAudioTracks}
            isProcessing={isProcessing}
          />
        </div>
      </div>

      <SubSlateCard
        open={showSubSlate}
        onClose={() => {
          setShowSubSlate(false);
          updateSetting("subSlateMilestoneShown", true);
        }}
        milestone="10 transcriptions complete"
      />
    </>
  );
}
