# Gemma Lens

[English](README.md) | 日本語

ローカルの Gemma 4 E4B モデルで、画像・PDF・テキストを**完全オフライン**で解析するタスクトレイ常駐アプリです。
Rust + Tauri 2 製で、llama.cpp をプロセス内に組み込んでいます（外部サーバーや Ollama は不要）。
ウィンドウは持たず、タスクトレイに常駐して、LINE 風のチャット画面を `http://localhost:1420` でブラウザに提供します。

## クイックスタート

### 1. クローン

```bash
git clone https://github.com/pkaichi/gemma-lens.git
cd gemma-lens
```

### 2. セットアップ

<details open>
<summary><b>Linux / WSL (Ubuntu)</b></summary>

```bash
# ビルドに必要なパッケージ（初回のみ）
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libssl-dev clang libclang-dev patchelf file
# Vulkan バックエンド用（--features vulkan）
sudo apt install -y libvulkan-dev glslc spirv-headers
# Rust: https://rustup.rs   Node.js 22 以降と pnpm: corepack enable

# JS の依存パッケージ
pnpm install

# モデル（約 5GB、初回のみ）→ リポジトリ直下の models/
pnpm fetch-models
```

</details>

<details open>
<summary><b>Windows (PowerShell)</b></summary>

```powershell
# ビルドに必要なツール（初回のみ）。Build Tools のインストーラーでは「C++ によるデスクトップ開発」を選ぶ
winget install Rustlang.Rustup OpenJS.NodeJS.LTS Kitware.CMake LLVM.LLVM Microsoft.VisualStudio.2022.BuildTools
winget install KhronosGroup.VulkanSDK   # --features vulkan 用
corepack enable                         # pnpm

# JS の依存パッケージ
pnpm install

# モデル（約 5GB、初回のみ）→ リポジトリ直下の models\
pnpm fetch-models:win
```

</details>

### 3. ビルド・実行

```bash
pnpm app:dev                              # 開発モードで起動（CPU のみ）
pnpm tauri dev --features vulkan          # 開発モードで起動 + Vulkan（GPU）

pnpm app:build --features vulkan          # インストーラー → src-tauri/target/release/bundle/
                                          #   Linux: deb/, appimage/   Windows: nsis/*-setup.exe
```

初回は llama.cpp をコンパイルするので数分かかります。
WSL で `/mnt/c` 以下にあるとビルドが遅いので、気になる場合はビルド出力を Linux 側に移してください:
`export CARGO_TARGET_DIR=$HOME/.cache/gemma-lens-target`

テスト: `cd src-tauri && cargo test`（Rust）、`pnpm check`（Svelte / TypeScript）

## インストール（利用者向け）

1. [Releases](https://github.com/pkaichi/gemma-lens/releases/latest) からインストーラーをダウンロード
   - Windows: `Gemma Lens_<バージョン>_x64-setup.exe`（ユーザー単位でインストール。管理者権限は不要）
   - Linux: `.deb` または `.AppImage`
2. 同じページからモデルのダウンロード用スクリプトを保存し、一度だけ実行（約 5GB）
   - Windows: `powershell -ExecutionPolicy Bypass -File fetch-models.ps1`
   - Linux: `bash fetch-models.sh`
3. Gemma Lens を起動。モデルがまだ無い場合は、チャット画面にこの手順と置き場所のフォルダが表示されます。
   ダウンロードが終わると自動でモデルを読み込みます（再起動は不要）

コード署名をしていないため、Windows では初回起動時に SmartScreen の警告が出ます（「詳細情報」→「実行」）。

## 仕組み

```mermaid
flowchart LR
    subgraph App["Tauri アプリ（1 プロセス・トレイのみ）"]
        Tray["トレイメニュー<br/>チャット / 設定 / 終了"]
        Server["server.rs<br/>axum（127.0.0.1）<br/>UI ファイル + /api/*"]
        Engine["engine/<br/>ワーカースレッド<br/>llama.cpp + mtmd"]
        Server -->|"解析リクエスト（チャネル）"| Engine
        Engine -->|"状態 / 生成トークン"| Server
    end
    Browser["ブラウザ<br/>Svelte 5 の UI<br/>View / ViewModel / Model"]
    Models[("models/*.gguf")]
    Browser <-->|"HTTP<br/>fetch / SSE / NDJSON"| Server
    Tray -->|"開く"| Browser
    Models --> Engine
```

| 層 | 場所 |
|---|---|
| View | `src/App.svelte`（ルーティング）、`src/lib/views/chat/`（チャット画面）、`src/lib/views/config/`（`/config`） |
| ViewModel | `src/lib/viewmodels/chatViewModel.svelte.ts`、`configViewModel.svelte.ts` |
| Model（フロントエンド） | `src/lib/models/`（HTTP API クライアント、設定の読み書き、添付ファイルの読み込み、型） |
| Model（Rust） | `src-tauri/src/engine/`（推論エンジン、プロンプトの組み立て） |
| HTTP サーバー（Rust） | `src-tauri/src/server.rs`（localhost で UI と API を提供） |
| トレイ（Rust） | `src-tauri/src/tray.rs`（トレイメニュー、ブラウザで開く） |
| 設定（Rust） | `src-tauri/src/settings.rs`（生成の設定。JSON で保存） |

### モデル

- `gemma-4-E4B-it-Q4_0.gguf`（4.6GB）+ 画像エンコーダ `mmproj-gemma-4-E4B-it-Q8_0.gguf`（0.56GB）、Apache-2.0
- インストーラーには含めません（NSIS は 2GB までのため）。`fetch-models.ps1` / `fetch-models.sh` で一度だけダウンロードします
- ダウンロードは中断しても続きから再開します。途中のファイルは `*.part` に書き、SHA256 が一致してから正式な名前に変えます。
  アプリがテキストのみで読み込んでしまわないよう、画像エンコーダを先に取得します

モデルは**アプリの隣の `models` フォルダ**に置きます。エクスプローラーなどから見つけられるので、
後から `.gguf` を追加したり入れ替えたりできます。

| 環境 | モデルフォルダ |
|---|---|
| Windows（インストーラー） | インストール先の `models\`（例: `%LOCALAPPDATA%\Gemma Lens\models`） |
| Linux（AppImage） | `.AppImage` ファイルと同じ場所の `models/` |
| Linux（deb） | `~/.local/share/io.github.pkaichi.gemmalens/models`（`/usr/bin` の隣は書き込めないため） |
| 開発時 | リポジトリ直下の `models/` |

スクリプトも同じフォルダを自動で選びます（リポジトリ → インストール済みのアプリ / スクリプトと同じ場所の AppImage → ユーザーフォルダ）。
別のフォルダを使う場合はスクリプトに指定し（`-Dest <フォルダ>` / `bash fetch-models.sh <フォルダ>`）、
アプリには `GEMMA_LENS_MODEL_DIR` で場所を伝えます。モデルが無い時は、正しいフォルダを指定したコマンドがチャット画面に表示されます。

起動時は次のようにモデルを探します:

```mermaid
flowchart TD
    Start([アプリ起動]) --> Search["順に探す:<br/>1. GEMMA_LENS_MODEL_DIR<br/>2. アプリの隣の models/<br/>3. ユーザーフォルダ（deb）"]
    Search -->|見つかった| Load["モデルを読み込む"]
    Search -->|見つからない| Place["置き場所を決める:<br/>GEMMA_LENS_MODEL_DIR → 書き込めればアプリの隣の models/<br/>→ ユーザーフォルダ"]
    Place --> Wait["状態: missingModel<br/>チャット画面に手順とコマンドを表示<br/>3 秒ごとに確認"]
    Wait -->|ファイルが置かれた| Load
    Load --> Mmproj{"mmproj が<br/>ある？"}
    Mmproj -->|はい| Vision([準備完了: 画像とテキスト])
    Mmproj -->|いいえ| Text([準備完了: テキストのみ])
```

### llama.cpp のバックエンド（実行時に読み込み）

llama.cpp は `dynamic-backends` でビルドしています。CPU 用のコード（SSE4.2 から AVX-512 / Zen 4 まで命令セットごとに 1 つ）と
各 GPU 用のバックエンドがそれぞれ共有ライブラリになっていて、アプリが起動時に読み込みます。
そのため 1 つのビルドでどの PC でも動き、その PC で使えるものを選びます。ドライバーが無ければそのバックエンドを使わないだけです。

```mermaid
flowchart LR
    Start([起動]) --> LoadAll["backends/ のライブラリをすべて読み込む"]
    LoadAll --> Pick{"使える GPU がある？"}
    Pick -->|"CUDA > ROCm > Metal > Vulkan"| GPU["その GPU 1 つに全層を載せる"]
    Pick -->|"無い、または設定で GPU をオフ"| CPU["CPU<br/>（使える最速の命令セット）"]
    GPU -->|"読み込み失敗（VRAM 不足など）"| CPU
```

- 同じ GPU が CUDA と Vulkan の両方から見えていても、使う GPU は 1 つだけです
- ビルドに必要なもの: Vulkan → `libvulkan-dev glslc spirv-headers`（Ubuntu）/ LunarG Vulkan SDK（Windows）、
  CUDA → CUDA Toolkit 12.8 以降（RTX 50 シリーズに必要）、`--features vulkan,cuda`
- `build.rs` が同梱するライブラリを `src-tauri/bundle-libs/`（Git 管理外）に集めます:
  `lib/`（libllama、libggml など起動時に読み込むもの）→ リソースのルート、`backends/` → `backends/`
- バックエンドの探索順: `GEMMA_LENS_BACKENDS_DIR` → `<resource>/backends` → 実行ファイルと同じ場所の `backends/` →（開発時）ビルド出力
- WSL には GPU 用の Vulkan ドライバーが無い（NVIDIA は CUDA のみ提供）ため、WSL では Vulkan のデバイスは見つかりません

### PDF

PDF はブラウザ側で pdf.js を使って読みます（日本語用の CMap も同梱しているのでオフラインで動きます）。

```mermaid
flowchart TD
    PDF[/PDF/] --> Extract["ページごとにテキストを抽出（NFKC）<br/>ほぼ文字が無いページ（スキャン）は画像にする"]
    Extract --> Fits{"1 回で読める量？"}
    Fits -->|はい| Send["質問と一緒にそのまま送る"]
    Fits -->|いいえ| Split["分割する<br/>約 4,500 トークン / ページ画像は最大 3 枚"]
    Split --> Read["分割したものを順に読み<br/>質問に関係する内容を抜き出す（温度 0）"]
    Read --> Merge["抜き出したメモをまとめて回答"]
```

- メモは会話に残るので、続けて質問しても PDF を読み直しません（`src/lib/models/pdfChunker.ts`、`pdfReader.ts`）
- 1 ファイルあたり 200 ページ・100MB まで

## 使い方

起動するとタスクトレイにアイコンが出て、既定のブラウザで `http://localhost:1420` を開きます。

- トレイメニュー: 状態、**チャットを開く**、**設定を開く**、**Gemma Lens を終了**（Windows / macOS は左クリックでチャットを開く）
- もう一度起動しても 2 つ目は立ち上がらず、ブラウザでチャットを開くだけです
- 起動時にブラウザを開かない場合は `GEMMA_LENS_NO_BROWSER=1`
- WSL: ブラウザは `explorer.exe` 経由で Windows 側に開きます。WSLg にはタスクトレイが無いので、終了は Ctrl+C

### 設定ページ

設定（システムプロンプト、温度、最大トークン数、GPU の使用）は `http://localhost:1420/config`（別名 `/settings`）で変更します。
**「GPU が使える場合は使う」** を切り替えると、GPU / CPU でモデルを読み込み直します
（CUDA / Vulkan / Metal 対応ビルドで GPU がある場合のみ。それ以外は常に CPU で動き、切り替えは無効になります）。
チャット画面からはあえてリンクしていません。設定はアプリの設定フォルダの `settings.json` に保存します
（Linux: `~/.config/io.github.pkaichi.gemmalens/`）。

### HTTP サーバーと API

| | ポート 1420 | Rust の HTTP サーバー |
|---|---|---|
| 配布版 | Rust が提供（UI + API） | `127.0.0.1:1420` |
| `pnpm app:dev` | Vite（`/api` を Rust へ転送） | `127.0.0.1:1430` |

- `127.0.0.1` でのみ待ち受け、localhost 以外の `Host` ヘッダーは拒否します（DNS リバインディング対策）
- ポートは `GEMMA_LENS_PORT` で変更できます
- API: `GET /api/status`、`GET /api/status/stream`（SSE）、`POST /api/analyze`（会話を送り、NDJSON で受け取る）、
  `POST /api/cancel`、`GET|PUT|DELETE /api/settings`

## インストーラーのビルド

`pnpm app:build` は `src-tauri/tauri.bundle.conf.json` を読み込み、llama.cpp のライブラリ・バックエンド・
`LICENSE`・`THIRD_PARTY_NOTICES.md` を同梱します（モデルは含めません）。
インストーラーの種類は OS ごとに分けています: `tauri.linux.conf.json`（deb、AppImage）、`tauri.windows.conf.json`（NSIS、ユーザー単位でインストール）。

## リリース

`.github/workflows/release.yml`（GitHub Actions）でビルドしてリリースします。

```mermaid
flowchart LR
    Bump["バージョンを上げる<br/>package.json、Cargo.toml、<br/>tauri.conf.json"] --> Tag["git tag v0.1.0<br/>git push origin v0.1.0"]
    Tag --> Check["CI: タグとバージョンが<br/>一致するか確認"]
    Check --> Draft["CI: 下書きのリリースを作成<br/>+ fetch-models スクリプト"]
    Draft --> Win["CI: Windows ビルド<br/>NSIS + Vulkan"]
    Draft --> Linux["CI: Linux ビルド<br/>deb / AppImage + Vulkan"]
    Win --> Review["下書きを確認して<br/>手動で公開"]
    Linux --> Review
```

- 手動実行（Actions → Release → Run workflow）ではビルドだけ行い、インストーラーを Artifacts に保存します。タグを付ける前の確認に使えます
- CUDA は CI ではビルドしません（ツールのインストールとビルドに時間がかかりすぎるため）。NVIDIA の GPU でも Vulkan で動きます
- macOS: Metal は自動で有効になります。CI はまだ未対応です

## ライセンス

Gemma Lens は [MIT ライセンス](LICENSE) で公開しています。
同梱している他のソフト（llama.cpp、PDF.js、Tauri など）と、別途ダウンロードする Gemma 4 モデルのライセンスは
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にまとめています。どちらのファイルもアプリと一緒にインストールされます。
