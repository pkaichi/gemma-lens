# Gemma Lens が使うモデルをダウンロードする（Windows 用。最初に一度だけ実行）。
# アプリ本体はネットワークに接続しないので、モデルはこのスクリプトで取得する。
# Gemma 4 は Apache-2.0 ライセンス。
# ファイル名とハッシュは scripts/fetch-models.sh と揃えること。
#
# 使い方: powershell -ExecutionPolicy Bypass -File fetch-models.ps1 [-Dest <保存先>]
#   保存先を省略した場合（アプリが探す場所と同じ）:
#   1. 環境変数 GEMMA_LENS_MODEL_DIR
#   2. リポジトリ内で実行した場合（開発時）: リポジトリ直下の models
#   3. インストール済みの Gemma Lens のフォルダの models（例: %LOCALAPPDATA%\Gemma Lens\models）
#   4. 見つからない・書き込めない場合: %LOCALAPPDATA%\io.github.pkaichi.gemmalens\models
#   アプリが起動中なら、ダウンロードが終わると自動で読み込む。
param(
  [string]$Dest
)

$ErrorActionPreference = "Stop"
# 日本語や記号が化けないよう、出力を UTF-8 に揃える（既定はコンソールのコードページ）
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
# 進捗表示があると Invoke-WebRequest が極端に遅くなるため消す
$ProgressPreference = "SilentlyContinue"

# インストーラーが登録したアンインストール情報から、Gemma Lens のインストール先を探す
function Find-InstallDir {
  $keys = @(
    "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
    "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
    "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*"
  )
  foreach ($entry in Get-ItemProperty -Path $keys -ErrorAction SilentlyContinue) {
    if ($entry.DisplayName -ne "Gemma Lens") { continue }
    if ($entry.InstallLocation) { return $entry.InstallLocation.Trim('"') }
    if ($entry.UninstallString) { return Split-Path -Parent $entry.UninstallString.Trim('"') }
  }
  return $null
}

function Test-Writable([string]$Dir) {
  try {
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $probe = Join-Path $Dir ".write-test"
    [System.IO.File]::WriteAllText($probe, "")
    Remove-Item -LiteralPath $probe -Force
    return $true
  } catch {
    return $false
  }
}

function Get-DefaultDest {
  if ($env:GEMMA_LENS_MODEL_DIR) { return $env:GEMMA_LENS_MODEL_DIR }
  $repo = Split-Path -Parent $PSScriptRoot
  if (Test-Path -LiteralPath (Join-Path $repo "src-tauri") -PathType Container) { return Join-Path $repo "models" }
  $installDir = Find-InstallDir
  if ($installDir) {
    $models = Join-Path $installDir "models"
    if (Test-Writable $models) { return $models }
  }
  # src-tauri/tauri.conf.json の identifier と揃える
  return Join-Path $env:LOCALAPPDATA "io.github.pkaichi.gemmalens\models"
}

if (-not $Dest) { $Dest = Get-DefaultDest }
Write-Host "保存先: $Dest"

$Repo = "ggml-org/gemma-4-E4B-it-GGUF"
# 画像エンコーダを先に取得する（本体が先に揃うと、アプリがテキストのみで読み込んでしまうため）
$Files = @(
  @{ Name = "mmproj-gemma-4-E4B-it-Q8_0.gguf"; Sha256 = "9257f21a0f5358204b4a612cff83fad2e56412f4f607f0049331ce60c0cf9d34" },
  @{ Name = "gemma-4-E4B-it-Q4_0.gguf";        Sha256 = "a555b900214b477d8880e7832e0b8925e139b0159640036b09fe472b6f2097f2" }
)

function Test-Sha256([string]$Path, [string]$Expected) {
  if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $false }
  $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
  return $actual -ieq $Expected
}

New-Item -ItemType Directory -Force -Path $Dest | Out-Null
# Windows 10 以降は curl.exe が標準で入っている。中断からの再開 (-C -) に使う
$curl = Get-Command curl.exe -ErrorAction SilentlyContinue

foreach ($file in $Files) {
  $out = Join-Path $Dest $file.Name
  if (Test-Sha256 $out $file.Sha256) {
    Write-Host "✓ $($file.Name) (取得済み)"
    continue
  }

  # 途中のファイルは .part に書き、確認できてから名前を変える（アプリが不完全なファイルを読まないように）
  $part = "$out.part"
  $url = "https://huggingface.co/$Repo/resolve/main/$($file.Name)"
  Write-Host "↓ $($file.Name) をダウンロードしています…"
  if ($curl) {
    & $curl.Source -fL --retry 3 -C - -o $part $url
    if ($LASTEXITCODE -ne 0) { throw "ダウンロードに失敗しました (curl 終了コード $LASTEXITCODE): $url" }
  } else {
    Invoke-WebRequest -Uri $url -OutFile $part -UseBasicParsing
  }

  Write-Host "  SHA256 を確認しています…"
  if (-not (Test-Sha256 $part $file.Sha256)) {
    Remove-Item -LiteralPath $part -Force
    throw "$($file.Name) のハッシュが一致しません。もう一度実行してください。"
  }
  Move-Item -LiteralPath $part -Destination $out -Force
  Write-Host "✓ $($file.Name)"
}

Write-Host "完了: $Dest"
