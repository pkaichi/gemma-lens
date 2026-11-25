<script lang="ts">
  import type { AnalyzerViewModel } from "../viewmodels/analyzerViewModel.svelte";

  let { vm }: { vm: AnalyzerViewModel } = $props();
  let body: HTMLDivElement;

  // 生成中は末尾に自動スクロール
  $effect(() => {
    vm.output;
    if (vm.isRunning && body) body.scrollTop = body.scrollHeight;
  });
</script>

<div class="panel output">
  <div class="head">
    <h2>結果</h2>
    <button type="button" disabled={vm.output.length === 0} onclick={() => vm.copyOutput()}>コピー</button>
  </div>

  <div class="body" bind:this={body}>
    {#if vm.error}
      <p class="error">{vm.error}</p>
    {/if}
    {#if vm.output}
      <pre>{vm.output}</pre>
    {:else if vm.stage === "encoding"}
      <p class="muted">画像・文書を読み込んでいます…</p>
    {:else if !vm.error}
      <p class="muted">画像やテキストを添付して「解析する」を押してください。ネットワークには一切接続しません。</p>
    {/if}
  </div>

  {#if vm.stats}
    <footer>
      入力 {vm.stats.promptTokens} tok ・ 出力 {vm.stats.generatedTokens} tok ・
      {(vm.stats.elapsedMs / 1000).toFixed(1)} 秒 ・ {vm.stats.tokensPerSecond.toFixed(1)} tok/s
      {#if vm.stats.cancelled}・ 中断{/if}
    </footer>
  {/if}
</div>

<style>
  .output { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  .body { flex: 1; overflow-y: auto; min-height: 0; }
  pre {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: inherit;
    line-height: 1.7;
  }
  .muted { color: var(--muted); }
  .error { color: var(--danger); white-space: pre-wrap; }
  footer { border-top: 1px solid var(--border); padding-top: 8px; font-size: 12px; color: var(--muted); }
</style>
