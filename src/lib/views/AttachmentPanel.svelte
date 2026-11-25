<script lang="ts">
  import type { AnalyzerViewModel } from "../viewmodels/analyzerViewModel.svelte";

  let { vm }: { vm: AnalyzerViewModel } = $props();
  let dragging = $state(false);
  let fileInput: HTMLInputElement;

  function onDrop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    if (e.dataTransfer?.files) vm.addFiles(Array.from(e.dataTransfer.files));
  }

  function onPick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (input.files) vm.addFiles(Array.from(input.files));
    input.value = "";
  }

  const kb = (n: number) => `${Math.max(1, Math.round(n / 1024))} KB`;
</script>

<div class="panel">
  <h2>添付（画像・テキスト）</h2>
  <button
    type="button"
    class="drop"
    class:dragging
    ondragover={(e) => { e.preventDefault(); dragging = true; }}
    ondragleave={() => (dragging = false)}
    ondrop={onDrop}
    onclick={() => fileInput.click()}
  >
    ここにファイルをドロップ / クリックして選択 / Ctrl+V で貼り付け
  </button>
  <input bind:this={fileInput} type="file" multiple hidden onchange={onPick}
    accept="image/*,.txt,.md,.csv,.tsv,.json,.log,.xml,.html,.yaml,.yml,.toml" />

  {#each vm.notices as n}
    <p class="notice">{n}</p>
  {/each}

  {#if 0 < vm.attachments.length}
    <ul>
      {#each vm.attachments as a (a.id)}
        <li>
          {#if a.kind === "image"}
            <img src={a.dataUrl} alt={a.name} />
          {:else}
            <span class="doc">TXT</span>
          {/if}
          <span class="name" title={a.name}>{a.name}</span>
          <span class="size">{kb(a.size)}</span>
          <button type="button" class="remove" aria-label="削除" onclick={() => vm.removeAttachment(a.id)}>×</button>
        </li>
      {/each}
    </ul>
    <button type="button" class="clear" onclick={() => vm.clearAttachments()}>すべて削除</button>
  {/if}
</div>

<style>
  .drop {
    width: 100%;
    padding: 20px 8px;
    border: 2px dashed var(--border);
    border-radius: 8px;
    color: var(--muted);
    background: transparent;
  }
  .drop.dragging { border-color: var(--accent); color: var(--accent); }
  .notice { color: var(--warn); margin: 6px 0 0; font-size: 12px; }
  ul { list-style: none; padding: 0; margin: 8px 0 0; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; align-items: center; gap: 8px; }
  img, .doc {
    width: 44px; height: 44px; object-fit: cover; border-radius: 4px; flex: none;
    border: 1px solid var(--border);
  }
  .doc { display: grid; place-items: center; font-size: 11px; color: var(--muted); }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { color: var(--muted); font-size: 12px; }
  .remove { padding: 2px 8px; }
  .clear { margin-top: 8px; font-size: 12px; }
</style>
