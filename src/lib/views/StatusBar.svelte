<script lang="ts">
  import type { AnalyzerViewModel } from "../viewmodels/analyzerViewModel.svelte";

  let { vm }: { vm: AnalyzerViewModel } = $props();
</script>

<header>
  <h1>Gemma Lens</h1>
  <span class="offline">オフライン動作</span>
  <div class="status {vm.status.state}">
    <span class="dot"></span>
    {#if vm.status.state === "loading"}
      {vm.status.message}
    {:else if vm.status.state === "ready"}
      {vm.status.modelName} — {vm.status.vision ? "画像+テキスト" : "テキストのみ"}
    {:else}
      エラー: {vm.status.message}
    {/if}
  </div>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  h1 { margin: 0; font-size: 16px; }
  .offline {
    font-size: 11px;
    color: var(--muted);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 1px 8px;
  }
  .status { margin-left: auto; display: flex; align-items: center; gap: 6px; color: var(--muted); }
  .status.error { color: var(--danger); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--warn); }
  .ready .dot { background: var(--ok); }
  .error .dot { background: var(--danger); }
  .loading .dot { animation: pulse 1s infinite alternate; }
  @keyframes pulse { to { opacity: 0.3; } }
</style>
