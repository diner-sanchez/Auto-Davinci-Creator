$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$script:AppRoot = Split-Path -Parent $PSScriptRoot
$script:RepoRoot = Split-Path -Parent $script:AppRoot
$script:TauriRoot = Join-Path $script:AppRoot "src-tauri"
$script:AdobeRoot = Join-Path $script:RepoRoot "Adobe-Extension"
$script:CargoTargetDir = "C:\ct"
$script:FfmpegVersion = "V8.0.0"
$script:FfmpegArchiveSha256 = "4bfa6b3f3e4eac124cd9141d43e2819abb050b33c2fdc6e30b180b5e0b34281a"
$script:FfmpegExeSha256 = "152331b6f2c4d8c7c7818b7a01ea5d1695ffb0102615ee64893697cbe18797d2"
$script:FfmpegAssetName = "ffmpeg-x86_64-pc-windows-msvc.zip"
$script:FfmpegExeName = "ffmpeg-x86_64-pc-windows-msvc.exe"
$script:FfmpegUrl = "https://github.com/tmoroney/ffmpeg-binaries/releases/download/$script:FfmpegVersion/$script:FfmpegAssetName"
$script:FfmpegBinDir = Join-Path $script:TauriRoot "binaries"
$script:FfmpegExePath = Join-Path $script:FfmpegBinDir $script:FfmpegExeName
$script:FfmpegMarkerPath = Join-Path $script:FfmpegBinDir "ffmpeg-source.json"

function Assert-WindowsHost {
  if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    throw "Windows x64 is required for setup:win and build:win."
  }
  if (-not [Environment]::Is64BitOperatingSystem) {
    throw "A 64-bit Windows installation is required."
  }
}

function Assert-Command {
  param(
    [Parameter(Mandatory = $true)][string]$Name,
    [Parameter(Mandatory = $true)][string]$InstallHint
  )

  if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
    throw "$Name was not found. $InstallHint"
  }
}

function Get-Sha256 {
  param([Parameter(Mandatory = $true)][string]$Path)

  $sha256 = [Security.Cryptography.SHA256]::Create()
  $stream = [IO.File]::OpenRead($Path)
  try {
    return ([BitConverter]::ToString($sha256.ComputeHash($stream))).Replace("-", "").ToLowerInvariant()
  } finally {
    $stream.Dispose()
    $sha256.Dispose()
  }
}

function Test-FfmpegExecutable {
  $process = New-Object System.Diagnostics.Process
  $process.StartInfo.FileName = $script:FfmpegExePath
  $process.StartInfo.Arguments = "-version"
  $process.StartInfo.UseShellExecute = $false
  $process.StartInfo.CreateNoWindow = $true
  $process.StartInfo.RedirectStandardOutput = $true
  $process.StartInfo.RedirectStandardError = $true

  try {
    if (-not $process.Start()) {
      return $false
    }
    $output = $process.StandardOutput.ReadToEnd()
    $errorOutput = $process.StandardError.ReadToEnd()
    $process.WaitForExit()
    $versionLine = (($output + "`n" + $errorOutput) -split "`r?`n" |
      Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
      Select-Object -First 1)
    if ($versionLine) {
      Write-Host $versionLine
    }
    return $process.ExitCode -eq 0
  } finally {
    $process.Dispose()
  }
}

function Import-Vs2022Environment {
  $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
  if (-not (Test-Path -LiteralPath $vswhere)) {
    throw "vswhere.exe was not found. Install Visual Studio Build Tools 2022 with Desktop development with C++."
  }

  $installationPath = & $vswhere -latest -products * -version "[17.0,18.0)" -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($installationPath)) {
    throw "Visual Studio Build Tools 2022 with the x64 C++ toolchain was not found. Visual Studio 2026 is not supported by the current CMake baseline."
  }

  $script:VsInstallationPath = $installationPath.Trim()
  $vsDevCmd = Join-Path $script:VsInstallationPath "Common7\Tools\VsDevCmd.bat"
  if (-not (Test-Path -LiteralPath $vsDevCmd)) {
    throw "VsDevCmd.bat was not found under $installationPath."
  }

  $environmentLines = & cmd.exe /d /s /c "`"$vsDevCmd`" -no_logo -arch=x64 -host_arch=x64 >nul && set"
  if ($LASTEXITCODE -ne 0) {
    throw "Visual Studio 2022 x64 developer environment initialization failed."
  }

  foreach ($line in $environmentLines) {
    $separator = $line.IndexOf("=")
    if ($separator -gt 0) {
      $name = $line.Substring(0, $separator)
      $value = $line.Substring($separator + 1)
      Set-Item -Path "Env:$name" -Value $value
    }
  }
}

function Initialize-NativeBuildEnvironment {
  Assert-WindowsHost
  Import-Vs2022Environment

  $userCargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
  if (-not (Get-Command rustup -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath (Join-Path $userCargoBin "rustup.exe"))) {
    $env:Path = "$userCargoBin;$env:Path"
  }

  Assert-Command -Name "node" -InstallHint "Install the Node.js version documented by the project."
  Assert-Command -Name "npm.cmd" -InstallHint "Install npm with Node.js."
  Assert-Command -Name "rustup" -InstallHint "Install stable Rust for x86_64-pc-windows-msvc with rustup."
  Assert-Command -Name "cargo" -InstallHint "Install stable Rust for x86_64-pc-windows-msvc with rustup."
  Assert-Command -Name "cmake" -InstallHint "Install CMake and add it to PATH."

  $hostTriple = (& rustc -vV | Select-String -Pattern "^host: (.+)$").Matches.Groups[1].Value
  if ($LASTEXITCODE -ne 0 -or $hostTriple -ne "x86_64-pc-windows-msvc") {
    throw "The active Rust host is '$hostTriple'; x86_64-pc-windows-msvc is required. Run rustup default stable-x86_64-pc-windows-msvc."
  }

  $installedTargets = & rustup target list --installed
  if ($LASTEXITCODE -ne 0 -or $installedTargets -notcontains "x86_64-pc-windows-msvc") {
    throw "Rust target x86_64-pc-windows-msvc is missing. Run rustup target add x86_64-pc-windows-msvc."
  }

  $cmakeHelp = & cmake --help
  if ($LASTEXITCODE -ne 0 -or ($cmakeHelp -join "`n") -notmatch "Visual Studio 17 2022") {
    throw "The installed CMake does not support the Visual Studio 17 2022 generator."
  }

  $ninjaPath = Join-Path $script:VsInstallationPath "Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja\ninja.exe"
  if (-not (Test-Path -LiteralPath $ninjaPath)) {
    throw "ninja.exe was not found in Visual Studio Build Tools 2022. Install the C++ CMake tools for Windows component."
  }

  if (-not $env:LIBCLANG_PATH -or -not (Test-Path -LiteralPath (Join-Path $env:LIBCLANG_PATH "libclang.dll"))) {
    $defaultLlvmBin = Join-Path $env:ProgramFiles "LLVM\bin"
    if (Test-Path -LiteralPath (Join-Path $defaultLlvmBin "libclang.dll")) {
      $env:LIBCLANG_PATH = $defaultLlvmBin
    } else {
      throw "libclang.dll was not found. Install LLVM and set LIBCLANG_PATH to its bin directory."
    }
  }

  if (-not $env:VULKAN_SDK -or -not (Test-Path -LiteralPath $env:VULKAN_SDK)) {
    $vulkanRoot = "C:\VulkanSDK"
    $latestSdk = Get-ChildItem -LiteralPath $vulkanRoot -Directory -ErrorAction SilentlyContinue |
      Sort-Object Name -Descending |
      Select-Object -First 1
    if ($latestSdk) {
      $env:VULKAN_SDK = $latestSdk.FullName
    } else {
      throw "Vulkan SDK was not found. Install a LunarG Vulkan SDK and set VULKAN_SDK."
    }
  }

  $vulkanBin = Join-Path $env:VULKAN_SDK "Bin"
  if (-not (Test-Path -LiteralPath (Join-Path $vulkanBin "glslc.exe"))) {
    throw "glslc.exe was not found under VULKAN_SDK\Bin. Install the complete Vulkan SDK."
  }
  if (-not (Test-Path -LiteralPath (Join-Path $env:VULKAN_SDK "Lib\vulkan-1.lib"))) {
    throw "vulkan-1.lib was not found under VULKAN_SDK\Lib. Install the complete Vulkan SDK."
  }

  $ninjaBin = Split-Path -Parent $ninjaPath
  $env:Path = "$ninjaBin;$vulkanBin;$env:LIBCLANG_PATH;$env:Path"
  $env:CMAKE_GENERATOR = "Ninja"
  $env:CARGO_TARGET_DIR = $script:CargoTargetDir
  New-Item -ItemType Directory -Force -Path $script:CargoTargetDir | Out-Null

  Write-Host "Windows build environment ready:"
  Write-Host "  Rust: $(& rustc --version)"
  Write-Host "  Cargo: $(& cargo --version)"
  Write-Host "  Node: $(& node --version)"
  Write-Host "  npm: $(& npm.cmd --version)"
  Write-Host "  CMake: $((& cmake --version | Select-Object -First 1))"
  Write-Host "  Ninja: $(& $ninjaPath --version)"
  Write-Host "  LIBCLANG_PATH: $env:LIBCLANG_PATH"
  Write-Host "  VULKAN_SDK: $env:VULKAN_SDK"
  Write-Host "  CARGO_TARGET_DIR: $env:CARGO_TARGET_DIR"
}

function Test-FfmpegReady {
  if (-not (Test-Path -LiteralPath $script:FfmpegExePath) -or -not (Test-Path -LiteralPath $script:FfmpegMarkerPath)) {
    return $false
  }

  try {
    $marker = Get-Content -Raw -LiteralPath $script:FfmpegMarkerPath | ConvertFrom-Json
    if ($marker.version -ne $script:FfmpegVersion -or $marker.archiveSha256 -ne $script:FfmpegArchiveSha256) {
      return $false
    }
    if ((Get-Sha256 -Path $script:FfmpegExePath) -ne $script:FfmpegExeSha256) {
      return $false
    }
    return Test-FfmpegExecutable
  } catch {
    return $false
  }
}

function Install-PinnedFfmpeg {
  if (Test-FfmpegReady) {
    Write-Host "Pinned FFmpeg sidecar is already prepared."
    return
  }

  $tempRoot = Join-Path ([IO.Path]::GetTempPath()) ("autosubs-ffmpeg-" + [Guid]::NewGuid().ToString("N"))
  $archivePath = Join-Path $tempRoot $script:FfmpegAssetName
  $extractPath = Join-Path $tempRoot "extracted"
  New-Item -ItemType Directory -Force -Path $tempRoot, $extractPath, $script:FfmpegBinDir | Out-Null

  try {
    Write-Host "Downloading pinned FFmpeg $script:FfmpegVersion..."
    Invoke-WebRequest -Uri $script:FfmpegUrl -OutFile $archivePath
    $actualHash = Get-Sha256 -Path $archivePath
    if ($actualHash -ne $script:FfmpegArchiveSha256) {
      throw "FFmpeg archive checksum mismatch. Expected $script:FfmpegArchiveSha256, received $actualHash."
    }

    Expand-Archive -LiteralPath $archivePath -DestinationPath $extractPath
    $extractedExe = Get-ChildItem -LiteralPath $extractPath -Recurse -File -Filter $script:FfmpegExeName | Select-Object -First 1
    if (-not $extractedExe) {
      throw "The verified archive does not contain $script:FfmpegExeName."
    }

    Copy-Item -LiteralPath $extractedExe.FullName -Destination $script:FfmpegExePath -Force
    $marker = [ordered]@{
      version = $script:FfmpegVersion
      source = $script:FfmpegUrl
      archiveSha256 = $script:FfmpegArchiveSha256
      executableSha256 = $script:FfmpegExeSha256
      preparedAtUtc = [DateTime]::UtcNow.ToString("o")
    }
    $marker | ConvertTo-Json | Set-Content -LiteralPath $script:FfmpegMarkerPath -Encoding utf8

    if (-not (Test-FfmpegExecutable)) {
      throw "The prepared FFmpeg sidecar failed its version check."
    }
  } finally {
    if (Test-Path -LiteralPath $tempRoot) {
      Remove-Item -LiteralPath $tempRoot -Recurse -Force
    }
  }
}

function Assert-FfmpegReady {
  if (-not (Test-FfmpegReady)) {
    throw "The pinned FFmpeg sidecar is missing or invalid. Run npm run setup:win first."
  }
}

function Assert-NpmDependencies {
  $appCli = Join-Path $script:AppRoot "node_modules\@tauri-apps\cli"
  $adobeCli = Join-Path $script:AdobeRoot "node_modules\vite"
  if (-not (Test-Path -LiteralPath $appCli) -or -not (Test-Path -LiteralPath $adobeCli)) {
    throw "npm dependencies are incomplete. Run npm run setup:win first."
  }
}

function Assert-SigningPrerequisites {
  $thumbprint = "4913cafc886d055b1634b0e191ede45034563b4a"
  $certificate = Get-ChildItem -Path Cert:\CurrentUser\My, Cert:\LocalMachine\My -ErrorAction SilentlyContinue |
    Where-Object { $_.Thumbprint -and $_.Thumbprint.ToLowerInvariant() -eq $thumbprint } |
    Select-Object -First 1
  if (-not $certificate) {
    throw "Certum signing certificate $thumbprint was not found in the CurrentUser or LocalMachine certificate store."
  }
  if ([string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY)) {
    throw "TAURI_SIGNING_PRIVATE_KEY is required for a signed updater build."
  }
  if ([string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD)) {
    throw "TAURI_SIGNING_PRIVATE_KEY_PASSWORD is required for a signed updater build."
  }
}
