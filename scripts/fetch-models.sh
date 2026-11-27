#!/usr/bin/env bash
# Gemma Lens が使うモデルをダウンロードする（Linux / macOS 用。最初に一度だけ実行）。
# アプリ本体はネットワークに接続しないので、モデルはこのスクリプトで取得する。
# Gemma 4 は Apache-2.0 ライセンス。
# ファイル名とハッシュは scripts/fetch-models.ps1 と揃えること。
#
# 使い方: bash fetch-models.sh [保存先]
#   保存先を省略した場合（アプリが探す場所と同じ）:
#   1. 環境変数 GEMMA_LENS_MODEL_DIR
#   2. リポジトリ内で実行した場合（開発時）: リポジトリ直下の models
#   3. このスクリプトと同じフォルダに Gemma Lens の AppImage がある場合: その隣の models
#   4. それ以外（deb 版など）: ~/.local/share/io.github.pkaichi.gemmalens/models
#   アプリが起動中なら、ダウンロードが終わると自動で読み込む。
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
IDENTIFIER="io.github.pkaichi.gemmalens" # src-tauri/tauri.conf.json の identifier と揃える

default_dest() {
  if [[ -n "${GEMMA_LENS_MODEL_DIR:-}" ]]; then
    echo "$GEMMA_LENS_MODEL_DIR"
  elif [[ -d "$SCRIPT_DIR/../src-tauri" ]]; then
    echo "$(cd "$SCRIPT_DIR/.." && pwd)/models"
  elif compgen -G "$SCRIPT_DIR/*[Gg]emma*[Ll]ens*.AppImage" >/dev/null; then
    echo "$SCRIPT_DIR/models"
  elif [[ "$(uname -s)" == "Darwin" ]]; then
    echo "$HOME/Library/Application Support/$IDENTIFIER/models"
  else
    echo "${XDG_DATA_HOME:-$HOME/.local/share}/$IDENTIFIER/models"
  fi
}
DEST="${1:-$(default_dest)}"
mkdir -p "$DEST"

if command -v sha256sum >/dev/null; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
else
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
fi

REPO="ggml-org/gemma-4-E4B-it-GGUF"
# ファイル名  SHA256
# 画像エンコーダを先に取得する（本体が先に揃うと、アプリがテキストのみで読み込んでしまうため）
FILES=(
  "mmproj-gemma-4-E4B-it-Q8_0.gguf 9257f21a0f5358204b4a612cff83fad2e56412f4f607f0049331ce60c0cf9d34"
  "gemma-4-E4B-it-Q4_0.gguf a555b900214b477d8880e7832e0b8925e139b0159640036b09fe472b6f2097f2"
)

for entry in "${FILES[@]}"; do
  read -r name sha <<<"$entry"
  out="$DEST/$name"
  if [[ -f "$out" ]] && [[ "$(sha256 "$out")" == "$sha" ]]; then
    echo "✓ $name (取得済み)"
    continue
  fi
  # 途中のファイルは .part に書き、確認できてから名前を変える（アプリが不完全なファイルを読まないように）
  part="$out.part"
  echo "↓ $name をダウンロードしています…"
  curl -fL --retry 3 -C - -o "$part" "https://huggingface.co/$REPO/resolve/main/$name"
  echo "  SHA256 を確認しています…"
  if [[ "$(sha256 "$part")" != "$sha" ]]; then
    rm -f "$part"
    echo "✗ $name のハッシュが一致しません。もう一度実行してください。" >&2
    exit 1
  fi
  mv -f "$part" "$out"
  echo "✓ $name"
done

echo "完了: $DEST"
