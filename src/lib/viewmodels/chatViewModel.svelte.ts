// ViewModel: チャット画面の状態と操作。View はこのクラスの状態を表示し、メソッドを呼ぶだけ。
import { analyzerService } from "../models/analyzerService";
import { AttachmentError, loadAttachment } from "../models/attachmentLoader";
import { toWireMessages } from "../models/chatMapper";
import { DEFAULT_PROMPT, PRESETS } from "../models/presets";
import type { Attachment, ChatMessage, EngineStatus, Preset, StreamEvent } from "../models/types";

let nextId = 0;
const newId = () => `msg-${Date.now()}-${nextId++}`;

export class ChatViewModel {
  // --- 状態 ---
  status = $state<EngineStatus>({ state: "loading", message: "エンジンに接続しています…" });
  messages = $state<ChatMessage[]>([]);
  draft = $state("");
  pending = $state<Attachment[]>([]);
  notices = $state<string[]>([]);

  readonly presets: Preset[] = PRESETS;

  // --- 派生状態 ---
  readonly isReady = $derived(this.status.state === "ready");
  readonly visionEnabled = $derived(this.status.state === "ready" && this.status.vision);
  readonly isRunning = $derived(
    this.messages.some((m) => m.state === "encoding" || m.state === "generating"),
  );
  readonly canSend = $derived(
    this.isReady && !this.isRunning && (0 < this.draft.trim().length || 0 < this.pending.length),
  );

  private promptTokens = 0;

  /** 画面表示時に呼ぶ。戻り値の関数で購読を解除する。 */
  init(): () => void {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    analyzerService
      .onStatus((s) => (this.status = s))
      .then((fn) => (disposed ? fn() : (unlisten = fn)));
    analyzerService
      .getStatus()
      .then((s) => {
        // イベントで先に新しい状態が届いていたら上書きしない
        if (this.status.state === "loading") this.status = s;
      })
      .catch((e) => (this.status = { state: "error", message: String(e) }));

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  async addFiles(files: Iterable<File>): Promise<void> {
    const notices: string[] = [];
    for (const file of files) {
      try {
        const attachment = await loadAttachment(file);
        if (attachment.kind === "image" && this.isReady && !this.visionEnabled) {
          notices.push(`${attachment.name}: 画像エンコーダが無効のため画像は送れません`);
          continue;
        }
        this.pending.push(attachment);
      } catch (e) {
        notices.push(e instanceof AttachmentError ? e.message : `${file.name}: 読み込みに失敗しました`);
      }
    }
    this.notices = notices;
  }

  removePending(id: string): void {
    this.pending = this.pending.filter((a) => a.id !== id);
  }

  applyPreset(preset: Preset): void {
    this.draft = preset.prompt;
  }

  async send(): Promise<void> {
    if (!this.canSend) return;

    this.messages.push({
      id: newId(),
      role: "user",
      text: this.draft.trim() || DEFAULT_PROMPT,
      attachments: this.pending,
      createdAt: Date.now(),
      state: "done",
    });
    this.draft = "";
    this.pending = [];
    this.notices = [];

    const request = { messages: toWireMessages(this.messages) };
    this.messages.push({
      id: newId(),
      role: "assistant",
      text: "",
      attachments: [],
      createdAt: Date.now(),
      state: "encoding",
    });
    // push 後の要素はリアクティブなプロキシなので、これを書き換えれば画面に反映される
    const reply = this.messages[this.messages.length - 1];

    try {
      await analyzerService.analyze(request, (event) => this.handleEvent(reply, event));
    } catch (e) {
      reply.state = "error";
      reply.error = String(e);
    }
  }

  async cancel(): Promise<void> {
    if (this.isRunning) await analyzerService.cancel();
  }

  /** 会話をリセットする。生成中なら止める。 */
  async newChat(): Promise<void> {
    await this.cancel();
    this.messages = [];
    this.notices = [];
  }

  async copy(message: ChatMessage): Promise<void> {
    if (0 < message.text.length) await navigator.clipboard.writeText(message.text);
  }

  private handleEvent(reply: ChatMessage, event: StreamEvent): void {
    switch (event.type) {
      case "started":
        this.promptTokens = event.promptTokens;
        reply.state = "generating";
        break;
      case "token":
        reply.text += event.text;
        break;
      case "done": {
        const seconds = event.elapsedMs / 1000;
        reply.stats = {
          promptTokens: this.promptTokens,
          generatedTokens: event.generatedTokens,
          elapsedMs: event.elapsedMs,
          tokensPerSecond: 0 < seconds ? event.generatedTokens / seconds : 0,
        };
        reply.state = event.cancelled ? "cancelled" : "done";
        reply.createdAt = Date.now();
        break;
      }
      case "error":
        reply.state = "error";
        reply.error = event.message;
        break;
    }
  }
}
