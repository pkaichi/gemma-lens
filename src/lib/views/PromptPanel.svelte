<script lang="ts">
  import type { AnalyzerViewModel } from "../viewmodels/analyzerViewModel.svelte";

  let { vm }: { vm: AnalyzerViewModel } = $props();
  let showSettings = $state(false);

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      vm.analyze();
    }
  }
</script>

<div class="panel">
  <h2>指示</h2>
  <div class="presets">
    {#each vm.presets as p}
      <button type="button" onclick={() => vm.applyPreset(p)}>{p.label}</button>
    {/each}
  </div>
  <textarea rows="5" placeholder="何を解析しますか？（Ctrl+Enter で実行）"
    bind:value={vm.prompt} onkeydown={onKeydown}></textarea>

  <button type="button" class="toggle" onclick={() => (showSettings = !showSettings)}>
    {showSettings ? "▾" : "▸"} 詳細設定
  </button>
  {#if showSettings}
    <div class="settings">
      <label>
        システムプロンプト
        <textarea rows="3" bind:value={vm.systemPrompt}></textarea>
      </label>
      <label>
        温度 {vm.temperature.toFixed(2)}（0 で決定的）
        <input type="range" min="0" max="2" step="0.05" bind:value={vm.temperature} />
      </label>
      <label>
        最大生成トークン
        <input type="number" min="16" max="8192" step="16" bind:value={vm.maxTokens} />
      </label>
    </div>
  {/if}

  <div class="actions">
    {#if vm.isRunning}
      <button type="button" class="danger" onclick={() => vm.cancel()}>停止</button>
    {/if}
    <button type="button" class="primary" disabled={!vm.canAnalyze} onclick={() => vm.analyze()}>
      {vm.stage === "encoding" ? "入力を処理中…" : vm.stage === "generating" ? "生成中…" : "解析する"}
    </button>
  </div>
</div>

<style>
  .panel { display: flex; flex-direction: column; gap: 8px; }
  .presets { display: flex; flex-wrap: wrap; gap: 6px; }
  .presets button { font-size: 12px; padding: 4px 10px; border-radius: 999px; }
  textarea { width: 100%; resize: vertical; }
  .toggle { align-self: flex-start; border: none; background: none; color: var(--muted); padding: 0; }
  .settings { display: flex; flex-direction: column; gap: 10px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .actions { display: flex; justify-content: flex-end; gap: 8px; }
</style>
