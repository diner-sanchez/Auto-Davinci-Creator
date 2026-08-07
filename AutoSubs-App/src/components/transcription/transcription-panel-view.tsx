import * as React from "react";
import { PlayCircle, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Card } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { ModelPicker } from "@/components/settings/model-picker";
import { useSettingsStore } from "@/stores/settings-store";
import type {
  Model,
  TimelineInfo,
  Track,
} from "@/types";
import { TranscriptionHeader } from "./transcription-header";
import { CompletionStepItem } from "@/components/processing/completion-step-item";
import { ProcessingStepsList } from "./processing-steps-list";
import { RunSummaryCard } from "./run-summary";
import { CompactSettingsRow, SectionHeader } from "./section-row";
import {
  TimelineTrackSelector,
  formatLocalizedTrackNumber,
} from "./source-section";
import { LanguageButton } from "./language-button";
import { OptionsRow } from "./options-row";
import { type ProcessingStep } from "./utils";

export interface TranscriptionPanelViewProps {
  modelsState: Model[];
  selectedModelIndex: number;
  selectedLanguage: string;
  onSelectModel: (modelIndex: number) => void;
  downloadingModel: string | null;
  downloadProgress: number;
  openModelSelector: boolean;
  onOpenModelSelectorChange: (open: boolean) => void;
  isSmallScreen: boolean;
  processingSteps: ProcessingStep[];
  progressContainerRef: React.RefObject<HTMLDivElement>;
  onExportToFile: () => void;
  onViewSubtitles?: () => void;
  onOpenMediaExplorer?: () => void;
  isSubtitleViewerOpen?: boolean;
  timelineInfo: TimelineInfo;
  onStart?: () => void;
  onCancel?: () => void;
  onStartNewTranscription: () => void | Promise<void>;
  onRefreshAudioTracks?: () => Promise<void>;
  isProcessing?: boolean;
}

export function TranscriptionPanelView({
  modelsState,
  selectedModelIndex,
  selectedLanguage,
  onSelectModel,
  downloadingModel,
  downloadProgress,
  openModelSelector,
  onOpenModelSelectorChange,
  isSmallScreen,
  processingSteps,
  progressContainerRef,
  onExportToFile,
  onViewSubtitles,
  onOpenMediaExplorer,
  isSubtitleViewerOpen = false,
  timelineInfo,
  onStart,
  onCancel,
  onStartNewTranscription,
  onRefreshAudioTracks,
  isProcessing,
}: TranscriptionPanelViewProps) {
  const { t, i18n } = useTranslation();
  const selectedTracks = useSettingsStore((s) => s.selectedInputTracks);
  const updateSetting = useSettingsStore((s) => s.updateSetting);

  const [isRefreshingTracks, setIsRefreshingTracks] = React.useState(false);

  const inputTracks: Track[] = React.useMemo(() => {
    if (!timelineInfo?.inputTracks) return [];
    return timelineInfo.inputTracks;
  }, [timelineInfo]);

  const handleRefreshAudioTracks = React.useCallback(async () => {
    if (!onRefreshAudioTracks || isRefreshingTracks) return;

    try {
      setIsRefreshingTracks(true);
      await onRefreshAudioTracks();
    } finally {
      setIsRefreshingTracks(false);
    }
  }, [isRefreshingTracks, onRefreshAudioTracks]);

  // Clean up selected tracks that no longer exist (runs on both manual and auto refresh)
  React.useEffect(() => {
    const currentSelectedTracks = selectedTracks;
    const validTrackIds = inputTracks.map((track) => track.value);

    // Don't wipe persisted selections while the track list is still loading
    // or when the host editor reports no audio tracks yet.
    if (validTrackIds.length === 0) return;

    const cleanedSelectedTracks = currentSelectedTracks.filter((trackId: string) =>
      validTrackIds.includes(trackId)
    );

    if (cleanedSelectedTracks.length !== currentSelectedTracks.length) {
      updateSetting("selectedInputTracks", cleanedSelectedTracks);
    }
  }, [inputTracks, selectedTracks, updateSetting]);

  const selectedTrackCount = selectedTracks.length;
  const hasProcessingSteps = processingSteps.some(
    (step) => step.isActive || step.isCompleted,
  );
  const showProcessing = isProcessing || hasProcessingSteps;
  const hasCompletedRun =
    !isProcessing && processingSteps.some((step) => step.isCompleted);

  const startDisabled =
    isProcessing || selectedTrackCount === 0 || inputTracks.length === 0;

  const formatSectionNumber = React.useCallback(
    (value: number) => formatLocalizedTrackNumber(value, i18n.language),
    [i18n.language],
  );

  const startButtonLabel =
    selectedTrackCount > 0 &&
    inputTracks.length > 0
      ? `${t("common.generateSubtitles")} (${selectedTrackCount})`
      : t("common.generateSubtitles");

  return (
    <div className="h-full flex flex-col relative">
      <TranscriptionHeader
        onViewSubtitles={onViewSubtitles}
        onOpenMediaExplorer={onOpenMediaExplorer}
        isSubtitleViewerOpen={isSubtitleViewerOpen}
      />

      <div className="flex-1 min-h-0 flex flex-col p-3.5 pt-1.5 pb-4">
        {showProcessing && (
          <ProcessingStepsList
            steps={processingSteps}
            isProcessing={isProcessing}
            containerRef={progressContainerRef}
          />
        )}

        {hasCompletedRun ? (
          <div className="flex-shrink-0 pt-3 flex flex-col gap-2.5">
            <CompletionStepItem
              onExportToFile={onExportToFile}
              onViewSubtitles={onViewSubtitles}
              isSubtitleViewerOpen={isSubtitleViewerOpen}
              timelineInfo={timelineInfo}
            />
            <Button
              type="button"
              onClick={onStartNewTranscription}
              size="lg"
              variant="default"
              className="w-full"
            >
              <PlayCircle className="size-4" />
              {t("common.startNewTranscription", "Start new transcription")}
            </Button>
          </div>
        ) : (
          <div className={showProcessing ? "flex-shrink-0" : "min-h-0 flex-1"}>
            <div
              className="flex h-full w-full flex-col gap-2.5"
              data-tour="transcription-controls"
            >
              {isProcessing ? (
                <RunSummaryCard
                  modelsState={modelsState}
                  selectedModelIndex={selectedModelIndex}
                />
              ) : (
                <>
                  <div className="z-50 flex min-h-0 flex-1 flex-col">
                    <SectionHeader
                      number={formatSectionNumber(1)}
                      label={t("actionBar.source", "Source")}
                    />
                    <div className="grid min-h-0 flex-1 grid-rows-1">
                      <TimelineTrackSelector
                        inputTracks={inputTracks}
                        onRefreshTracks={handleRefreshAudioTracks}
                        isRefreshingTracks={isRefreshingTracks}
                        className="row-start-1 col-start-1"
                      />
                    </div>
                  </div>

                  <Card className="z-50 overflow-hidden rounded-2xl bg-background p-0 shadow-none">
                    <CompactSettingsRow
                      number={formatSectionNumber(2)}
                      label={t("actionBar.language.title", "Language")}
                      className="border-b"
                    >
                      <LanguageButton />
                    </CompactSettingsRow>

                    <CompactSettingsRow
                      number={formatSectionNumber(3)}
                      label={t("actionBar.model", "Model")}
                      className="border-b"
                    >
                      <ModelPicker
                        modelsState={modelsState}
                        selectedModelIndex={selectedModelIndex}
                        selectedLanguage={selectedLanguage}
                        onSelectModel={onSelectModel}
                        downloadingModel={downloadingModel}
                        downloadProgress={downloadProgress}
                        open={openModelSelector}
                        onOpenChange={onOpenModelSelectorChange}
                        isSmallScreen={isSmallScreen}
                        triggerClassName="h-10 rounded-lg px-3 py-0"
                      />
                    </CompactSettingsRow>

                    <CompactSettingsRow
                      number={formatSectionNumber(4)}
                      label={t("actionBar.options", "Options")}
                    >
                      <OptionsRow />
                    </CompactSettingsRow>
                  </Card>

                  {/* Start Transcription */}
                  <div className="z-50 shadow-none">
                    <Button
                      onClick={onStart}
                      size="lg"
                      variant="default"
                      disabled={startDisabled}
                      className="w-full"
                    >
                      <PlayCircle className="size-4" />
                      {startButtonLabel}
                    </Button>
                  </div>
                </>
              )}
              {isProcessing && (
                <Button
                  onClick={onCancel}
                  size="lg"
                  variant="destructive"
                  className="w-full"
                >
                  <X className="size-4" />
                  {t("common.cancel")}
                </Button>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
