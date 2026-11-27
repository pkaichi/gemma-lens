<script lang="ts">
  import { tick } from "svelte";
  import type { ChatViewModel } from "../../viewmodels/chatViewModel.svelte";
  import MessageBubble from "./MessageBubble.svelte";
  import SetupGuide from "./SetupGuide.svelte";

  let { vm }: { vm: ChatViewModel } = $props();
  let list: HTMLDivElement;

  // 新しい発言・生成中のトークンで末尾へスクロール（ユーザーが上を読んでいる時は動かさない）
  let stickToBottom = true;
  function onScroll() {
    stickToBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
  }
  $effect(() => {
    const last = vm.messages[vm.messages.length - 1];
    void vm.messages.length;
    void last?.text;
    void last?.state;
    void last?.progress;
    if (!stickToBottom && last?.role !== "user") return;
    tick().then(() => list && (list.scrollTop = list.scrollHeight));
  });
</script>

<div class="list" bind:this={list} onscroll={onScroll}>
  {#if vm.missingModel}
    <SetupGuide {vm} />
  {:else if vm.messages.length === 0}
    <div class="empty">
      <p class="pill">画像・PDF・テキストを送ると、Gemma が解析して返信します</p>
      <p class="pill">ネットワークには一切接続しません</p>
    </div>
  {/if}
  {#each vm.messages as message (message.id)}
    <MessageBubble {message} onCopy={(m) => vm.copy(m)} />
  {/each}
</div>

<style>
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 14px 8px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: var(--chat-bg);
  }
  .empty {
    margin: auto;
    display: flex; flex-direction: column; align-items: center; gap: 8px;
    text-align: center;
  }
  .pill {
    margin: 0;
    padding: 5px 14px;
    border-radius: 999px;
    background: var(--pill-bg);
    color: var(--pill-text);
    font-size: 12px;
  }
</style>
