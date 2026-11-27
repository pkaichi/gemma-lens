<script lang="ts">
  import type { ChatViewModel } from "../../viewmodels/chatViewModel.svelte";
  import Icon from "../common/Icon.svelte";

  let { vm }: { vm: ChatViewModel } = $props();
  let fileInput: HTMLInputElement;
  let textarea: HTMLTextAreaElement;

  // 入力に合わせて高さを伸ばす（上限あり）
  $effect(() => {
    void vm.draft;
    if (!textarea) return;
    textarea.style.height = "auto";
    textarea.style.height = `${Math.min(textarea.scrollHeight, 160)}px`;
  });

  function onKeydown(e: KeyboardEvent) {
    // Enter で送信、Shift+Enter で改行。日本語変換の確定 Enter では送らない。
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      vm.send();
    }
  }

  function onPick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (input.files) vm.addFiles(Array.from(input.files));
    input.value = "";
  }

  function usePreset(prompt: (typeof vm.presets)[number]) {
    vm.applyPreset(prompt);
    textarea.focus();
  }
</script>

<div class="composer">
  {#if !vm.isRunning}
    <div class="quick">
      {#each vm.presets as p}
        <button type="button" onclick={() => usePreset(p)}>{p.label}</button>
      {/each}
    </div>
  {/if}

  {#each vm.notices as n}
    <p class="notice">{n}</p>
  {/each}

  {#if 0 < vm.loadingFiles}
    <p class="loading">ファイルを読み込んでいます…</p>
  {/if}

  {#if 0 < vm.pending.length}
    <ul class="pending">
      {#each vm.pending as a (a.id)}
        <li title={a.name}>
          {#if a.kind === "image"}
            <img src={a.dataUrl} alt={a.name} />
          {:else}
            <div class="doc">
              <Icon name="file" size={18} />
              <span>{a.kind === "pdf" ? `PDF ${a.totalPages}p` : a.name}</span>
            </div>
          {/if}
          <button type="button" class="remove" aria-label="{a.name} を外す" onclick={() => vm.removePending(a.id)}>
            <Icon name="close" size={12} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="bar">
    <button type="button" class="icon" title="ファイルを添付" aria-label="ファイルを添付" onclick={() => fileInput.click()}>
      <Icon name="plus" size={22} />
    </button>
    <input bind:this={fileInput} type="file" multiple hidden onchange={onPick}
      accept="image/*,.pdf,application/pdf,.txt,.md,.csv,.tsv,.json,.log,.xml,.html,.yaml,.yml,.toml" />

    <textarea bind:this={textarea} rows="1" bind:value={vm.draft} onkeydown={onKeydown}
      placeholder="メッセージを入力（Shift+Enter で改行）"></textarea>

    {#if vm.isRunning}
      <button type="button" class="action stop" title="停止" aria-label="停止" onclick={() => vm.cancel()}>
        <Icon name="stop" size={18} />
      </button>
    {:else}
      <button type="button" class="action send" title="送信" aria-label="送信" disabled={!vm.canSend} onclick={() => vm.send()}>
        <Icon name="send" size={18} />
      </button>
    {/if}
  </div>
</div>

<style>
  .composer {
    flex: none;
    background: var(--composer-bg);
    border-top: 1px solid var(--border);
    padding: 8px 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .quick { display: flex; gap: 6px; overflow-x: auto; scrollbar-width: none; }
  .quick button {
    flex: none;
    font-size: 12px;
    padding: 5px 12px;
    border-radius: 999px;
    border: 1px solid var(--accent);
    background: transparent;
    color: var(--accent);
  }
  .quick button:hover { background: var(--accent); color: var(--accent-text); }
  .notice { margin: 0; font-size: 12px; color: var(--warn); }
  .loading { margin: 0; font-size: 12px; color: var(--muted); }

  .pending { list-style: none; margin: 0; padding: 0; display: flex; gap: 8px; overflow-x: auto; }
  .pending li { position: relative; flex: none; }
  .pending img, .doc {
    width: 64px; height: 64px; border-radius: 10px; object-fit: cover;
    border: 1px solid var(--border); display: block;
  }
  .doc {
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px;
    background: var(--input-bg); color: var(--muted); font-size: 10px; padding: 4px;
  }
  .doc span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .remove {
    position: absolute; top: -6px; right: -6px;
    width: 20px; height: 20px; border-radius: 50%;
    border: none; background: rgba(0, 0, 0, 0.65); color: #fff;
    display: grid; place-items: center; padding: 0;
  }

  .bar { display: flex; align-items: flex-end; gap: 8px; }
  .icon {
    background: none; border: none; color: var(--muted);
    padding: 7px; border-radius: 50%; display: grid; place-items: center; flex: none;
  }
  .icon:hover { background: var(--input-bg); color: var(--text); }
  textarea {
    flex: 1;
    resize: none;
    border: none;
    border-radius: 18px;
    background: var(--input-bg);
    padding: 9px 14px;
    line-height: 1.5;
    max-height: 160px;
  }
  textarea:focus { outline: 2px solid var(--accent); outline-offset: -2px; }
  .action {
    width: 38px; height: 38px; border-radius: 50%; border: none; flex: none;
    display: grid; place-items: center; color: #fff;
  }
  .send { background: var(--send); }
  .stop { background: var(--danger); }
</style>
