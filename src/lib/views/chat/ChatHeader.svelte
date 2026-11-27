<script lang="ts">
  import type { ChatViewModel } from "../../viewmodels/chatViewModel.svelte";
  import Icon from "../common/Icon.svelte";

  let { vm }: { vm: ChatViewModel } = $props();
</script>

<header>
  <div class="avatar"><Icon name="lens" size={18} /></div>
  <div class="title">
    <h1>Gemma</h1>
    <div class="status {vm.status.state}">
      <span class="dot"></span>
      {#if vm.status.state === "loading"}
        {vm.status.message}
      {:else if vm.status.state === "missingModel"}
        モデルが見つかりません
      {:else if vm.status.state === "ready"}
        オフライン ・ {vm.status.gpu ? "GPU" : "CPU"} ・ {vm.status.vision ? "画像とテキスト" : "テキストのみ"}
      {:else}
        {vm.status.message}
      {/if}
    </div>
  </div>
  <button type="button" class="icon" title="新しい会話" aria-label="新しい会話"
    disabled={vm.messages.length === 0} onclick={() => vm.newChat()}>
    <Icon name="new" />
  </button>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    background: var(--header-bg);
    color: var(--header-text);
    flex: none;
  }
  .avatar {
    width: 34px; height: 34px; border-radius: 50%;
    display: grid; place-items: center;
    background: var(--avatar-bg); color: #fff; flex: none;
  }
  .title { flex: 1; min-width: 0; }
  h1 { margin: 0; font-size: 15px; font-weight: 600; }
  .status {
    display: flex; align-items: center; gap: 5px;
    font-size: 11px; color: var(--header-muted);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .status.error { color: #ff9b9b; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); flex: none; }
  .ready .dot { background: #4cd471; }
  .error .dot { background: var(--danger); }
  .loading .dot { animation: pulse 1s infinite alternate; }
  @keyframes pulse { to { opacity: 0.3; } }
  .icon {
    background: none; border: none; color: var(--header-text);
    padding: 6px; border-radius: 8px; display: grid; place-items: center;
  }
  .icon:hover:not(:disabled) { background: rgba(255, 255, 255, 0.12); }
</style>
