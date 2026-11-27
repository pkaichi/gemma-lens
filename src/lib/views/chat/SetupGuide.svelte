<script lang="ts">
  import type { ChatViewModel } from "../../viewmodels/chatViewModel.svelte";

  let { vm }: { vm: ChatViewModel } = $props();

  const RELEASES_URL = "https://github.com/pkaichi/gemma-lens/releases/latest";
</script>

{#if vm.missingModel}
  {@const setup = vm.missingModel}
  <section class="guide">
    <h2>モデルを準備してください</h2>
    <p>
      解析に使うモデル（約 5GB）がまだありません。最初に一度だけダウンロードが必要です。
      ダウンロード後はネットワークに接続せずに動きます。
    </p>

    <ol>
      <li>
        <a href={RELEASES_URL} target="_blank" rel="noreferrer">リリースページ</a>
        からダウンロード用スクリプト <code>{setup.windows ? "fetch-models.ps1" : "fetch-models.sh"}</code> を保存します。
      </li>
      <li>
        保存したフォルダで{setup.windows ? " PowerShell を開き、" : ""}次のコマンドを実行します。
        <div class="copyable">
          <code>{setup.command}</code>
          <button type="button" onclick={() => vm.copySetup("command")}>
            {vm.copiedSetup === "command" ? "コピーしました" : "コピー"}
          </button>
        </div>
      </li>
      <li>完了すると自動で読み込みが始まります（アプリの再起動は不要です）。</li>
    </ol>

    <p class="sub">
      モデルの置き場所は次のフォルダです。手動で置く場合や、後でモデルを入れ替える場合はここに
      <code>{setup.file}</code> と画像エンコーダ（mmproj）を置いてください。
    </p>
    <div class="copyable">
      <code>{setup.dir}</code>
      <button type="button" onclick={() => vm.copySetup("dir")}>
        {vm.copiedSetup === "dir" ? "コピーしました" : "コピー"}
      </button>
    </div>
  </section>
{/if}

<style>
  .guide {
    margin: auto;
    max-width: 560px;
    width: 100%;
    box-sizing: border-box;
    padding: 18px 20px;
    border-radius: 14px;
    background: var(--bubble-ai);
    color: var(--bubble-ai-text);
    font-size: 13px;
    line-height: 1.6;
  }
  h2 { margin: 0 0 8px; font-size: 16px; }
  p { margin: 0 0 10px; }
  ol { margin: 0 0 12px; padding-left: 20px; }
  li { margin-bottom: 8px; }
  a { color: var(--accent); }
  code { font-size: 12px; }
  .sub { color: var(--muted); font-size: 12px; }
  .copyable {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--input-bg);
  }
  .copyable code { flex: 1; min-width: 0; word-break: break-all; }
  .copyable button {
    flex: none;
    border: 1px solid var(--border);
    background: var(--panel);
    border-radius: 6px;
    padding: 3px 10px;
    font-size: 12px;
    cursor: pointer;
  }
</style>
