<script lang="ts">
  // パスで画面を切り替える。/config（別名 /settings）はチャット画面からは辿れない設定ページ。
  import ChatPage from "./lib/views/chat/ChatPage.svelte";
  import ConfigPage from "./lib/views/config/ConfigPage.svelte";

  const CONFIG_PATHS = ["/config", "/settings"];
  const isConfig = CONFIG_PATHS.includes(location.pathname.replace(/\/+$/, ""));
</script>

{#if isConfig}
  <ConfigPage />
{:else}
  <ChatPage />
{/if}
