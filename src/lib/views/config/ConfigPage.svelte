<script lang="ts">
  import { onMount } from "svelte";
  import { ConfigViewModel } from "../../viewmodels/configViewModel.svelte";

  const vm = new ConfigViewModel();
  onMount(() => vm.init());
</script>

<div class="page">
  <header>
    <h1>Gemma Lens の設定</h1>
    <a href="/">チャットへ戻る</a>
  </header>

  {#if vm.status}
    <p class="status">
      {#if vm.status.state === "ready"}
        モデル: {vm.status.modelName}（{vm.status.vision ? "画像とテキスト" : "テキストのみ"}）
        ・ {vm.status.gpu ? `GPU: ${vm.status.gpu}` : "CPU で動作中"}
      {:else if vm.status.state === "loading"}
        {vm.status.message}
      {:else if vm.status.state === "missingModel"}
        モデルが見つかりません: {vm.status.dir}
      {:else}
        エラー: {vm.status.message}
      {/if}
    </p>
  {/if}

  <form onsubmit={(e) => { e.preventDefault(); vm.save(); }}>
    <section>
      <label for="system">システムプロンプト</label>
      <p class="hint">Gemma の役割や口調を指示します。空にすると指示なしになります。</p>
      <textarea id="system" rows="6" bind:value={vm.systemPrompt} disabled={vm.phase === "loading"}></textarea>
    </section>

    <section>
      <label for="temperature">温度 <output>{vm.temperature.toFixed(2)}</output></label>
      <p class="hint">低いほど答えが安定し、高いほど表現が多彩になります。0 にすると毎回同じ答えになります。</p>
      <input id="temperature" type="range" min="0" max="2" step="0.05" bind:value={vm.temperature} disabled={vm.phase === "loading"} />
    </section>

    <section>
      <label for="max-tokens">最大生成トークン</label>
      <p class="hint">1 回の返信の長さの上限です（16〜8192）。</p>
      <input id="max-tokens" type="number" min="16" max="8192" step="16" bind:value={vm.maxTokens} disabled={vm.phase === "loading"} />
    </section>

    <section>
      <div class="toggle-row">
        <div>
          <span class="label" id="gpu-label">GPU が使える場合は使う</span>
          <p class="hint">
            {#if vm.gpuAvailable}
              {vm.hardware.gpu} にモデルを載せて高速に動かします。切り替えるとモデルを読み込み直します（数十秒）。
            {:else}
              このビルドは CPU 版か、使える GPU が見つからないため、常に CPU で動きます。
              GPU を使うには CUDA / Vulkan 対応でビルドしてください。
            {/if}
          </p>
          {#if vm.fellBackToCpu}
            <p class="hint warn">GPU に読み込めなかったため（メモリ不足など）、CPU で動いています。</p>
          {/if}
        </div>
        <button
          type="button"
          class="switch"
          role="switch"
          aria-checked={vm.useGpu}
          aria-labelledby="gpu-label"
          disabled={vm.phase === "loading" || !vm.gpuAvailable}
          onclick={() => (vm.useGpu = !vm.useGpu)}
        >
          <span class="knob"></span>
        </button>
      </div>
    </section>

    {#if vm.message}
      <p class="message {vm.message.kind}">{vm.message.text}</p>
    {/if}

    <div class="actions">
      <button type="button" class="secondary" disabled={vm.phase !== "idle"} onclick={() => vm.reset()}>初期値に戻す</button>
      <button type="submit" class="primary" disabled={!vm.canSave}>{vm.phase === "saving" ? "保存中…" : "保存"}</button>
    </div>
  </form>
</div>

<style>
  .page { max-width: 720px; margin: 0 auto; padding: 24px 16px 48px; }
  header { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  h1 { margin: 0; font-size: 20px; }
  a { color: var(--accent); font-size: 13px; }
  .status { color: var(--muted); font-size: 13px; margin: 6px 0 20px; }
  form {
    display: flex; flex-direction: column; gap: 22px;
    background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 20px;
  }
  section { display: flex; flex-direction: column; gap: 6px; }
  label, .label { font-weight: 600; display: flex; gap: 8px; align-items: baseline; }
  .toggle-row { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; }
  .toggle-row .hint { margin-top: 6px; }
  .warn { color: var(--warn); }
  .switch {
    position: relative; flex: none;
    width: 46px; height: 26px; border-radius: 999px;
    border: none; padding: 0; background: var(--border);
    transition: background 0.15s;
  }
  .switch[aria-checked="true"] { background: var(--ok); }
  .switch:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .knob {
    position: absolute; top: 3px; left: 3px;
    width: 20px; height: 20px; border-radius: 50%;
    background: #fff; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
    transition: transform 0.15s;
  }
  .switch[aria-checked="true"] .knob { transform: translateX(20px); }
  output { font-weight: 400; color: var(--muted); font-variant-numeric: tabular-nums; }
  .hint { margin: 0; font-size: 12px; color: var(--muted); }
  textarea, input[type="number"] {
    width: 100%;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 10px;
  }
  textarea { resize: vertical; line-height: 1.6; }
  input[type="number"] { max-width: 160px; }
  textarea:focus, input:focus { outline: 2px solid var(--accent); outline-offset: -1px; }
  .message { margin: 0; font-size: 13px; }
  .message.ok { color: var(--ok); }
  .message.error { color: var(--danger); }
  .actions { display: flex; justify-content: flex-end; gap: 8px; }
  .actions button { border-radius: 8px; padding: 8px 18px; border: 1px solid var(--border); }
  .secondary { background: var(--panel); }
  .primary { background: var(--accent); color: var(--accent-text); border-color: var(--accent) !important; }
</style>
