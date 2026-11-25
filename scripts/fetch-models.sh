#!/usr/bin/env bash
# 開発・ビルド用マシンで一度だけ実行し、同梱するモデルを src-tauri/models に取得する。
# （配布されたアプリ自体はネットワークに接続しない）
# Gemma 4 は Apache-2.0 ライセンスのため再配布可能。
set -euo pipefail

REPO="ggml-org/gemma-4-E4B-it-GGUF"
DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/models"
mkdir -p "$DEST"

# ファイル名  SHA256
FILES=(
  "gemma-4-E4B-it-Q4_0.gguf a555b900214b477d8880e7832e0b8925e139b0159640036b09fe472b6f2097f2"
  "mmproj-gemma-4-E4B-it-Q8_0.gguf 9257f21a0f5358204b4a612cff83fad2e56412f4f607f0049331ce60c0cf9d34"
)

for entry in "${FILES[@]}"; do
  read -r name sha <<<"$entry"
  out="$DEST/$name"
  if [[ -f "$out" ]] && echo "$sha  $out" | sha256sum -c --status 2>/dev/null; then
    echo "✓ $name (取得済み)"
    continue
  fi
  echo "↓ $name をダウンロードしています…"
  curl -fL --retry 3 -C - -o "$out" "https://huggingface.co/$REPO/resolve/main/$name"
  echo "$sha  $out" | sha256sum -c -
done

echo "完了: $DEST"
