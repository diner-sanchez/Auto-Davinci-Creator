!macro NSIS_HOOK_POSTINSTALL
  CreateDirectory "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility"

  ; Remove old v2 entries to prevent duplicate Resolve Scripts menu items.
  Delete "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs V2.lua"
  Delete "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs\install_path.txt"
  Delete "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs\install_path.json"
  RMDir /r "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs"
  Delete "$COMMONAPPDATA\Blackmagic Design\DaVinci Resolve\Support\Workflow Integration Plugins\AutoSubs V2.lua"

  ; Generate AutoSubs.lua with the installation path baked in (no file read needed at launch)
  FileOpen $0 "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs.lua" w
  FileWrite $0 "local app_executable = [["
  FileWrite $0 $INSTDIR
  FileWrite $0 "\AutoSubs.exe]]$\r$\n"
  FileWrite $0 "local resources_folder = [["
  FileWrite $0 $INSTDIR
  FileWrite $0 "\resources]]$\r$\n"
  FileWrite $0 "local modules_path = resources_folder .. $\"\\modules$\"$\r$\n"
  FileWrite $0 "package.path = package.path .. $\";$\" .. modules_path .. $\"\\?.lua$\"$\r$\n"
  FileWrite $0 "local AutoSubs = require($\"autosubs_core$\")$\r$\n"
  FileWrite $0 "AutoSubs:Init(app_executable, resources_folder, false)$\r$\n"
  FileClose $0

  ; Remove redundant v3 modules copy (now loaded from install dir via package.path).
  RMDir /r "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs"

  ; Remove install_path.txt written by older versions
  Delete "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs\install_path.txt"

  ; Ensure Workflow Integration Plugins directory exists (do last just in case it fails)
  CreateDirectory "$COMMONAPPDATA\Blackmagic Design\DaVinci Resolve\Support\Workflow Integration Plugins"
  CopyFiles "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs.lua" "$COMMONAPPDATA\Blackmagic Design\DaVinci Resolve\Support\Workflow Integration Plugins"

!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Remove every launcher owned by AutoSubs so a later clean installation can
  ; never start a stale Lua server from an older application version.
  Delete "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs.lua"
  Delete "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs V2.lua"
  RMDir /r "$APPDATA\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\AutoSubs"
  Delete "$COMMONAPPDATA\Blackmagic Design\DaVinci Resolve\Support\Workflow Integration Plugins\AutoSubs.lua"
  Delete "$COMMONAPPDATA\Blackmagic Design\DaVinci Resolve\Support\Workflow Integration Plugins\AutoSubs V2.lua"
!macroend
