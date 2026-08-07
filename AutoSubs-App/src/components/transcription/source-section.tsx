import * as React from "react";
import { AudioLines, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/checkbox";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/utils";
import { useSettingsStore } from "@/stores/settings-store";
import type { Track } from "@/types";

const localizedDigits: Record<string, string[]> = {
  ja: ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"],
  ko: ["영", "일", "이", "삼", "사", "오", "육", "칠", "팔", "구"],
  zh: ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"],
};

export function formatLocalizedTrackNumber(value: number, language: string): string {
  const digits = localizedDigits[language.split("-")[0]?.toLowerCase()];
  if (digits) return String(value).replace(/\d/g, (digit) => digits[Number(digit)]);
  return new Intl.NumberFormat(language).format(value);
}

interface TimelineTrackSelectorProps {
  inputTracks: Track[];
  onRefreshTracks?: () => void;
  isRefreshingTracks?: boolean;
  className?: string;
}

export function TimelineTrackSelector({
  inputTracks,
  onRefreshTracks,
  isRefreshingTracks = false,
  className,
}: TimelineTrackSelectorProps) {
  const { t, i18n } = useTranslation();
  const selectedTracks = useSettingsStore((s) => s.selectedInputTracks);
  const exportRange = useSettingsStore((s) => s.exportRange);
  const updateSetting = useSettingsStore((s) => s.updateSetting);
  const [isSpinning, setIsSpinning] = React.useState(false);

  const toggleInputTrack = React.useCallback((trackId: string) => {
    const nextTracks = selectedTracks.includes(trackId)
      ? selectedTracks.filter((id) => id !== trackId)
      : [...selectedTracks, trackId];
    updateSetting("selectedInputTracks", nextTracks);
  }, [selectedTracks, updateSetting]);

  const handleRefreshClick = React.useCallback(() => {
    if (!onRefreshTracks || isRefreshingTracks) return;
    setIsSpinning(true);
    onRefreshTracks();
    window.setTimeout(() => setIsSpinning(false), 500);
  }, [onRefreshTracks, isRefreshingTracks]);

  return (
    <div className={cn("flex min-h-0 flex-1 flex-col overflow-hidden", className)} data-tour="audio-input">
      {inputTracks.length > 0 ? (
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border bg-background">
          <div className="flex items-center justify-between px-3 py-2">
            <div className="flex items-center gap-2">
              <span className="truncate text-xs font-medium text-muted-foreground">
                {selectedTracks.length > 0
                  ? t("actionBar.tracks.countSelected", { count: selectedTracks.length })
                  : t("actionBar.tracks.noneSelected")}
              </span>
              {onRefreshTracks && (
                <button onClick={handleRefreshClick} className="rounded-md p-1 text-muted-foreground hover:bg-muted" aria-label={t("actionBar.tracks.refresh")}>
                  <RefreshCw className={cn("size-3.5", isSpinning && "animate-spin")} />
                </button>
              )}
            </div>
            <label className="flex cursor-pointer items-center gap-2 text-xs font-medium text-muted-foreground">
              <span>{t("actionBar.tracks.exportRange.inout")}</span>
              <Switch
                checked={exportRange === "inout"}
                onCheckedChange={(checked) => updateSetting("exportRange", checked ? "inout" : "entire")}
              />
            </label>
          </div>
          <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto p-2 pt-0">
            {inputTracks.map((track, index) => {
              const checked = selectedTracks.includes(track.value);
              return (
                <button
                  type="button"
                  key={track.value}
                  className={cn("flex min-h-12 w-full items-center gap-3 rounded-2xl border px-3 py-2 text-left", checked ? "bg-card shadow-sm" : "border-transparent hover:bg-muted/50")}
                  onClick={() => toggleInputTrack(track.value)}
                >
                  <Checkbox checked={checked} tabIndex={-1} aria-hidden="true" className="pointer-events-none" />
                  <AudioLines className={cn("size-4", checked ? "text-foreground" : "text-muted-foreground")} />
                  <span className="min-w-0 flex-1 truncate text-sm font-medium">{track.label}</span>
                  <span className="flex h-7 min-w-7 items-center justify-center rounded-full border px-2 text-xs font-semibold">
                    {formatLocalizedTrackNumber(index + 1, i18n.language)}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      ) : (
        <div className="flex h-full items-center justify-center rounded-lg border border-dashed bg-muted/10 px-4 text-center">
          <p className="text-sm text-muted-foreground">{t("actionBar.tracks.createTrack")}</p>
        </div>
      )}
    </div>
  );
}
