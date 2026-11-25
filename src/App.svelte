<script lang="ts">
  import { onMount } from "svelte";
  import { AnalyzerViewModel } from "./lib/viewmodels/analyzerViewModel.svelte";
  import StatusBar from "./lib/views/StatusBar.svelte";
  import AttachmentPanel from "./lib/views/AttachmentPanel.svelte";
  import PromptPanel from "./lib/views/PromptPanel.svelte";
  import OutputPanel from "./lib/views/OutputPanel.svelte";

  const vm = new AnalyzerViewModel();
  onMount(() => vm.init());

  // クリップボードからの画像貼り付け
  function onPaste(e: ClipboardEvent) {
    const files = Array.from(e.clipboardData?.files ?? []);
    if (0 < files.length) {
      e.preventDefault();
      vm.addFiles(files);
    }
  }
</script>

<svelte:window onpaste={onPaste} />

<div class="app">
  <StatusBar {vm} />
  <main>
    <section class="left">
      <AttachmentPanel {vm} />
      <PromptPanel {vm} />
    </section>
    <section class="right">
      <OutputPanel {vm} />
    </section>
  </main>
</div>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  main {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(340px, 2fr) 3fr;
    gap: 12px;
    padding: 12px;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    overflow-y: auto;
  }
  .right {
    min-height: 0;
    display: flex;
  }
</style>
