<script lang="ts">
  import { onMount } from "svelte";
  import { ChatViewModel } from "../../viewmodels/chatViewModel.svelte";
  import ChatHeader from "./ChatHeader.svelte";
  import Composer from "./Composer.svelte";
  import MessageList from "./MessageList.svelte";

  const vm = new ChatViewModel();
  onMount(() => vm.init());

  let dragDepth = $state(0);

  function onPaste(e: ClipboardEvent) {
    const files = Array.from(e.clipboardData?.files ?? []);
    if (0 < files.length) {
      e.preventDefault();
      vm.addFiles(files);
    }
  }

  function onDrop(e: DragEvent) {
    e.preventDefault();
    dragDepth = 0;
    if (e.dataTransfer?.files) vm.addFiles(Array.from(e.dataTransfer.files));
  }
</script>

<svelte:window onpaste={onPaste} />

<div
  class="chat"
  role="presentation"
  ondragenter={(e) => { e.preventDefault(); dragDepth++; }}
  ondragover={(e) => e.preventDefault()}
  ondragleave={() => (dragDepth = Math.max(0, dragDepth - 1))}
  ondrop={onDrop}
>
  <ChatHeader {vm} />
  <MessageList {vm} />
  <Composer {vm} />

  {#if 0 < dragDepth}
    <div class="drop">ここにドロップして添付</div>
  {/if}
</div>

<style>
  .chat {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100vh;
    height: 100dvh;
    max-width: 900px;
    margin: 0 auto;
    background: var(--chat-bg);
  }
  .drop {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(20, 30, 50, 0.55);
    color: #fff;
    font-size: 16px;
    border: 3px dashed rgba(255, 255, 255, 0.8);
    pointer-events: none;
  }
</style>
