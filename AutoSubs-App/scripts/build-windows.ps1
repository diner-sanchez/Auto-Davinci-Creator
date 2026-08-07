param(
  [switch]$Signed
)

. (Join-Path $PSScriptRoot "windows-build-common.ps1")

Initialize-NativeBuildEnvironment
Assert-NpmDependencies
Assert-FfmpegReady

if ($Signed) {
  Assert-SigningPrerequisites
  Write-Host "Building signed Windows release with updater artifacts."
} else {
  Write-Host "Building unsigned local Windows release without updater artifacts."
}

Write-Host "Building and copying the Adobe CEP extension..."
Push-Location $script:AppRoot
try {
  & npm.cmd run build:adobe-extension
  if ($LASTEXITCODE -ne 0) {
    throw "Adobe CEP build failed."
  }

  $adobeManifest = Join-Path $script:TauriRoot "resources\com.autosubs.adobe\CSXS\manifest.xml"
  if (-not (Test-Path -LiteralPath $adobeManifest)) {
    throw "Adobe CEP build completed without copying CSXS\manifest.xml into the Tauri resources."
  }

  $tauriArguments = @("run", "tauri", "--", "build")
  if (-not $Signed) {
    $tauriArguments += @("--config", "src-tauri/tauri.windows.unsigned.conf.json")
  }
  $tauriArguments += @("--", "--no-default-features", "--features", "windows")

  $tauriBuildStartedAtUtc = [DateTime]::UtcNow
  & npm.cmd @tauriArguments
  if ($LASTEXITCODE -ne 0) {
    throw "Tauri Windows build failed."
  }
} finally {
  Pop-Location
}

$nsisDirectory = Join-Path $script:CargoTargetDir "release\bundle\nsis"
$installer = Get-ChildItem -LiteralPath $nsisDirectory -File -Filter "*.exe" -ErrorAction SilentlyContinue |
  Sort-Object LastWriteTimeUtc -Descending |
  Select-Object -First 1
if (-not $installer) {
  throw "Tauri reported success but no NSIS installer was found under $nsisDirectory."
}

if (-not $Signed) {
  $unexpectedUpdaterArtifacts = Get-ChildItem -LiteralPath (Join-Path $script:CargoTargetDir "release\bundle") -Recurse -File -ErrorAction SilentlyContinue |
    Where-Object {
      $_.LastWriteTimeUtc -ge $tauriBuildStartedAtUtc.AddSeconds(-2) -and
      ($_.Name -like "*.sig" -or $_.Name -like "*.nsis.zip")
    }
  if ($unexpectedUpdaterArtifacts) {
    throw "Unsigned build unexpectedly produced updater signature artifacts."
  }
}

$installerHash = Get-Sha256 -Path $installer.FullName
Write-Host "Windows installer: $($installer.FullName)"
Write-Host "SHA256: $installerHash"
