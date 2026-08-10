import { RotateCcw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuSeparator, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { useResolve } from "@/contexts/ResolveContext";

export function IntegrationStatus() {
  const { t } = useTranslation();
  const { timelineInfo, refresh } = useResolve();
  const connected = Boolean(timelineInfo?.timelineId);

  return (
    <div className="z-20 flex min-w-0 select-none items-center">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" className="flex h-7 min-w-0 items-center gap-1.5 px-1.5 text-xs">
            <img src="/davinci-resolve-logo.png" alt="DaVinci Resolve" className="size-5 shrink-0" />
            <span className="min-w-0 truncate">
              {connected ? timelineInfo.name || t("titlebar.resolve.tooltip.connected") : t("titlebar.status.disconnected")}
            </span>
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-80 z-50">
          <div className="px-2.5 py-2">
            <div className="flex items-start justify-between gap-3">
              <h3 className="text-base font-semibold">{t("titlebar.resolve.productName")}</h3>
              <Badge variant="outline" className={connected ? "border-green-200 bg-green-50 text-green-700" : "text-muted-foreground"}>
                {connected ? t("titlebar.resolve.tooltip.connected") : t("titlebar.resolve.tooltip.cantConnect")}
              </Badge>
            </div>
            <p className="mt-2 text-xs text-muted-foreground">
              {connected ? t("titlebar.resolve.tooltip.canGetAudio") : t("titlebar.resolve.tooltip.openResolve")}
            </p>
          </div>
          <DropdownMenuSeparator />
          <Button variant="ghost" className="w-full justify-start" onClick={() => void refresh()}>
            <RotateCcw className="size-4" />
            {t("common.refresh", "Refresh connection")}
          </Button>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
