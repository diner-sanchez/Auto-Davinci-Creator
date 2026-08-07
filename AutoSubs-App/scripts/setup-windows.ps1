. (Join-Path $PSScriptRoot "windows-build-common.ps1")

Initialize-NativeBuildEnvironment

Write-Host "Installing locked Adobe Extension dependencies..."
& npm.cmd ci --prefix $script:AdobeRoot
if ($LASTEXITCODE -ne 0) {
  throw "npm ci failed for Adobe-Extension."
}

Write-Host "Installing locked AutoSubs dependencies..."
& npm.cmd ci --prefix $script:AppRoot
if ($LASTEXITCODE -ne 0) {
  throw "npm ci failed for AutoSubs-App."
}

Install-PinnedFfmpeg
Write-Host "Windows setup completed successfully."
