param(
  [string]$WorkDir = (Join-Path $PSScriptRoot "_work")
)

$ErrorActionPreference = "Stop"
$revision = "8a726f5dedaf73ce1ad66be4d6575b8f2b4cf1c0"
$datasetFile = "default/train/0000.parquet"
$expectedSize = 484748571
$expectedSha256 = "bb057bc5c357c7a0601e57ec207e6689dfc48cedfbd7d8378f676f5f0071ba42"
$corpusDir = Join-Path $WorkDir "corpus"
$parquet = Join-Path $corpusDir "common-voice-17-es-train-0000.parquet"
$venv = Join-Path $WorkDir ".venv"
$python = Join-Path $venv "Scripts/python.exe"

New-Item -ItemType Directory -Force $corpusDir | Out-Null
if (-not (Test-Path $parquet) -or (Get-Item $parquet).Length -ne $expectedSize) {
  $url = "https://huggingface.co/datasets/Thermostatic/CommonVoice-17.0-Spanish/resolve/refs%2Fconvert%2Fparquet/${datasetFile}?download=true"
  Invoke-WebRequest $url -OutFile $parquet
}
$actualSha256 = (Get-FileHash -Algorithm SHA256 $parquet).Hash.ToLowerInvariant()
if ((Get-Item $parquet).Length -ne $expectedSize -or $actualSha256 -ne $expectedSha256) {
  throw "Common Voice parquet verification failed"
}

if (-not (Test-Path $python)) {
  python -m venv $venv
}
& $python -m pip install --disable-pip-version-check "pyarrow==25.0.0"
if ($LASTEXITCODE -ne 0) {
  throw "PyArrow installation failed"
}
$ffmpeg = (Get-Command ffmpeg -ErrorAction Stop).Source
& $python (Join-Path $PSScriptRoot "prepare-corpus.py") $parquet $corpusDir --ffmpeg $ffmpeg --target-seconds 600
if ($LASTEXITCODE -ne 0) {
  throw "Corpus construction failed"
}

[ordered]@{
  datasetRevision = $revision
  datasetRef = "refs/convert/parquet"
  datasetFile = $datasetFile
  sizeBytes = (Get-Item $parquet).Length
  sha256 = $actualSha256
  pyarrow = (& $python -c "import pyarrow; print(pyarrow.__version__)")
  ffmpeg = (& $ffmpeg -version | Select-Object -First 1)
} | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $WorkDir "corpus-evidence.json")
