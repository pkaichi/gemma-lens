# 開発・ビルド用マシンで一度だけ実行し、同梱するモデルを src-tauri/models に取得する（Windows 用）。
# （配布されたアプリ自体はネットワークに接続しない）
# Gemma 4 は Apache-2.0 ライセンスのため再配布可能。
# ファイル名とハッシュは scripts/fetch-models.sh と揃えること。
#
# 使い方: pnpm fetch-models:win
#   または powershell -ExecutionPolicy Bypass -File scripts/fetch-models.ps1 [-Dest <保存先>]
param(
  [string]$Dest = (Join-Path (Split-Path -Parent $PSScriptRoot) "src-tauri\models")
)

$ErrorActionPreference = "Stop"
# 日本語や記号が化けないよう、出力を UTF-8 に揃える（既定はコンソールのコードページ）
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
# 進捗表示があると Invoke-WebRequest が極端に遅くなるため消す
$ProgressPreference = "SilentlyContinue"

$Repo = "ggml-org/gemma-4-E4B-it-GGUF"
$Files = @(
  @{ Name = "gemma-4-E4B-it-Q4_0.gguf";        Sha256 = "a555b900214b477d8880e7832e0b8925e139b0159640036b09fe472b6f2097f2" },
  @{ Name = "mmproj-gemma-4-E4B-it-Q8_0.gguf"; Sha256 = "9257f21a0f5358204b4a612cff83fad2e56412f4f607f0049331ce60c0cf9d34" }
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

  $url = "https://huggingface.co/$Repo/resolve/main/$($file.Name)"
  Write-Host "↓ $($file.Name) をダウンロードしています…"
  if ($curl) {
    & $curl.Source -fL --retry 3 -C - -o $out $url
    if ($LASTEXITCODE -ne 0) { throw "ダウンロードに失敗しました (curl 終了コード $LASTEXITCODE): $url" }
  } else {
    Invoke-WebRequest -Uri $url -OutFile $out -UseBasicParsing
  }

  Write-Host "  SHA256 を確認しています…"
  if (-not (Test-Sha256 $out $file.Sha256)) {
    throw "$($file.Name) のハッシュが一致しません。ファイルを削除してもう一度実行してください: $out"
  }
  Write-Host "✓ $($file.Name)"
}

Write-Host "完了: $Dest"
