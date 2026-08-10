param(
  [string]$WorkDir = (Join-Path $PSScriptRoot "_work"),
  [switch]$SkipDownload
)

$ErrorActionPreference = "Stop"
$runtimeCommit = "5cbce71c65911a7e10639ac13b6ab6929e4c8f9e"
$modelRevision = "66e78021ab8f5f06133d1ab421ba4d348bda97c9"
$repository = "https://github.com/microsoft/VibeASR.cpp.git"
$runtimeDir = Join-Path $WorkDir "VibeASR.cpp"
$modelDir = Join-Path $WorkDir "models"

$modelFiles = @(
  @{
    Name = "vibeasr-lm-i2_s-embed-q6_k.gguf"
    Size = 992877600
    Sha256 = "fbe273d8dc2f2433bb25f849e19d77ea65aaa2188d12c20cee987ab6f321e002"
  },
  @{
    Name = "vibeasr-vae-encoder-i8_s.gguf"
    Size = 703080064
    Sha256 = "4941c82608c253ec066b5cc74d3dd11a5c8fef96cccbc5b87359ef0fe4338df6"
  }
)

New-Item -ItemType Directory -Force $WorkDir, $modelDir | Out-Null

if (-not (Test-Path (Join-Path $runtimeDir ".git"))) {
  git clone --recursive $repository $runtimeDir
}
git -C $runtimeDir fetch origin $runtimeCommit
git -C $runtimeDir checkout --detach $runtimeCommit
git -C $runtimeDir submodule update --init --recursive

$buildDir = Join-Path $runtimeDir "build"
cmake -S $runtimeDir -B $buildDir -G "MinGW Makefiles" -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_COMPILER=gcc -DCMAKE_CXX_COMPILER=g++ -DCMAKE_MAKE_PROGRAM=mingw32-make
cmake --build $buildDir --target asr_infer -j

if (-not $SkipDownload) {
  foreach ($model in $modelFiles) {
    $target = Join-Path $modelDir $model.Name
    if (-not (Test-Path $target) -or (Get-Item $target).Length -ne $model.Size) {
      $url = "https://huggingface.co/microsoft/VibeVoice-ASR-BitNet/resolve/$modelRevision/$($model.Name)?download=true"
      Invoke-WebRequest $url -OutFile $target
    }
    $actual = (Get-FileHash -Algorithm SHA256 $target).Hash.ToLowerInvariant()
    if ($actual -ne $model.Sha256 -or (Get-Item $target).Length -ne $model.Size) {
      throw "Model verification failed: $($model.Name)"
    }
  }
}

$binary = Join-Path $buildDir "bin/asr_infer.exe"
if (-not (Test-Path $binary)) {
  throw "VibeASR binary was not produced: $binary"
}

[ordered]@{
  runtimeCommit = (git -C $runtimeDir rev-parse HEAD)
  cmake = (cmake --version | Select-Object -First 1)
  gcc = (gcc --version | Select-Object -First 1)
  binary = $binary
  models = @($modelFiles | ForEach-Object {
    $path = Join-Path $modelDir $_.Name
    if (Test-Path $path) {
      [ordered]@{
        name = $_.Name
        sizeBytes = (Get-Item $path).Length
        sha256 = (Get-FileHash -Algorithm SHA256 $path).Hash.ToLowerInvariant()
      }
    }
  })
} | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $WorkDir "runtime-evidence.json")

Write-Host "VibeASR evaluation runtime ready at $binary"

