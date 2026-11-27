<script lang="ts">
  import type { ChatMessage } from "../../models/types";
  import Icon from "../common/Icon.svelte";

  let { message, onCopy }: { message: ChatMessage; onCopy: (m: ChatMessage) => void } = $props();

  const isUser = $derived(message.role === "user");
  const isWaiting = $derived(
    message.state === "reading" || message.state === "encoding" || (message.state === "generating" && message.text === ""),
  );
  const isStreaming = $derived(isWaiting || message.state === "generating");
  const time = $derived(
    new Date(message.createdAt).toLocaleTimeString("ja-JP", { hour: "2-digit", minute: "2-digit" }),
  );
  const images = $derived(message.attachments.filter((a) => a.kind === "image"));
  const files = $derived(message.attachments.filter((a) => a.kind !== "image"));
</script>

<div class="row" class:user={isUser}>
  {#if !isUser}
    <div class="avatar"><Icon name="lens" size={16} /></div>
  {/if}

  <div class="content">
    {#if !isUser}<div class="name">Gemma</div>{/if}

    {#each images as img (img.id)}
      <img class="photo" src={img.dataUrl} alt={img.name} />
    {/each}
    {#each files as file (file.id)}
      <div class="file">
        <Icon name="file" size={16} />
        <span>{file.name}</span>
        {#if file.kind === "pdf"}<small>{file.totalPages}ページ</small>{/if}
      </div>
    {/each}

    <div class="line">
      {#if isWaiting}
        <div class="bubble typing" aria-label="考え中">
          <span></span><span></span><span></span>
          {#if message.progress}<em>{message.progress}</em>{/if}
        </div>
      {:else if message.text || message.state === "error"}
        <div class="bubble" class:error={message.state === "error"}>
          {#if message.text}<p>{message.text}</p>{/if}
          {#if message.error}<p class="err">{message.error}</p>{/if}
        </div>
      {/if}

      {#if !isStreaming}
        <div class="meta">
          {#if !isUser && message.text}
            <button type="button" class="copy" title="コピー" aria-label="コピー" onclick={() => onCopy(message)}>
              <Icon name="copy" size={14} />
            </button>
          {/if}
          {#if message.state === "cancelled"}<span>中断</span>{/if}
          {#if message.stats}
            <span title="入力 {message.stats.promptTokens} tok / 出力 {message.stats.generatedTokens} tok / {message.stats.tokensPerSecond.toFixed(1)} tok/s">
              {(message.stats.elapsedMs / 1000).toFixed(1)}秒
            </span>
          {/if}
          <span>{time}</span>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .row { display: flex; gap: 8px; align-items: flex-start; }
  .row.user { justify-content: flex-end; }
  .avatar {
    width: 32px; height: 32px; border-radius: 50%; flex: none;
    display: grid; place-items: center; background: var(--avatar-bg); color: #fff;
  }
  .content { display: flex; flex-direction: column; gap: 4px; max-width: min(72%, 640px); min-width: 0; }
  .user .content { align-items: flex-end; }
  .name { font-size: 11px; color: var(--meta); }

  .line { display: flex; align-items: flex-end; gap: 6px; }
  .user .line { flex-direction: row-reverse; }

  .bubble {
    position: relative;
    padding: 8px 12px;
    border-radius: 16px;
    background: var(--bubble-ai);
    color: var(--bubble-ai-text);
    min-width: 0;
  }
  .user .bubble { background: var(--bubble-user); color: var(--bubble-user-text); }
  /* しっぽ */
  .bubble::before {
    content: "";
    position: absolute;
    top: 8px;
    width: 10px; height: 10px;
    background: inherit;
    left: -4px;
    transform: rotate(45deg);
    border-radius: 2px;
  }
  .user .bubble::before { left: auto; right: -4px; }
  .bubble p {
    position: relative;
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    line-height: 1.6;
  }
  .err { color: var(--danger); font-size: 13px; }
  .bubble.error p + p { margin-top: 6px; }

  .typing { display: flex; align-items: center; gap: 4px; padding: 12px 14px; }
  .typing em { font-style: normal; font-size: 12px; color: var(--meta); margin-left: 6px; position: relative; }
  .typing span {
    width: 7px; height: 7px; border-radius: 50%; background: var(--meta);
    animation: blink 1.2s infinite ease-in-out;
  }
  .typing span:nth-child(2) { animation-delay: 0.2s; }
  .typing span:nth-child(3) { animation-delay: 0.4s; }
  @keyframes blink { 0%, 80%, 100% { opacity: 0.25; } 40% { opacity: 1; } }

  .meta {
    display: flex; flex-direction: column; gap: 1px;
    font-size: 10px; color: var(--meta); white-space: nowrap; flex: none;
  }
  .user .meta { align-items: flex-end; }
  .copy {
    background: none; border: none; padding: 2px; color: var(--meta);
    opacity: 0; transition: opacity 0.15s;
  }
  .row:hover .copy, .copy:focus-visible { opacity: 1; }

  .photo {
    display: block; max-width: 240px; max-height: 240px; border-radius: 12px;
    object-fit: cover; background: var(--bubble-ai);
  }
  .file {
    display: flex; align-items: center; gap: 6px; padding: 8px 12px;
    border-radius: 12px; background: var(--bubble-ai); color: var(--bubble-ai-text);
    font-size: 13px; max-width: 260px;
  }
  .file span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .file small { color: var(--muted); flex: none; }
</style>
