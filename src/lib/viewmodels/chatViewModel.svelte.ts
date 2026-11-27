// ViewModel: チャット画面の状態と操作。View はこのクラスの状態を表示し、メソッドを呼ぶだけ。
import { analyzerService } from "../models/analyzerService";
import { AttachmentError, loadAttachment } from "../models/attachmentLoader";
import { toWireMessages } from "../models/chatMapper";
import { modelSetup } from "../models/modelSetup";
import { fitsInOneChunk } from "../models/pdfChunker";
import { CancelledError, readPdfInChunks, type CancelSignal } from "../models/pdfReader";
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
  /** 添付ファイル（PDF など）を読み込み中 */
  loadingFiles = $state(0);

  readonly presets: Preset[] = PRESETS;

  // --- 派生状態 ---
  readonly isReady = $derived(this.status.state === "ready");
  readonly visionEnabled = $derived(this.status.state === "ready" && this.status.vision);
  /** モデルが置かれていない時の案内（置き場所と実行コマンド）。置かれていれば null */
  readonly missingModel = $derived(
    this.status.state === "missingModel" ? modelSetup(this.status.dir, this.status.file) : null,
  );
  /** 案内のうち、直前にコピーしたもの */
  copiedSetup = $state<"dir" | "command" | null>(null);
  readonly isRunning = $derived(
    this.messages.some((m) => m.state === "reading" || m.state === "encoding" || m.state === "generating"),
  );
  readonly canSend = $derived(
    this.isReady &&
      !this.isRunning &&
      this.loadingFiles === 0 &&
      (0 < this.draft.trim().length || 0 < this.pending.length),
  );

  private promptTokens = 0;
  private signal: CancelSignal = { cancelled: false };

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

  /** モデルの置き場所、またはダウンロード用のコマンドをコピーする */
  async copySetup(kind: "dir" | "command"): Promise<void> {
    if (!this.missingModel) return;
    try {
      await navigator.clipboard.writeText(this.missingModel[kind]);
      this.copiedSetup = kind;
      setTimeout(() => (this.copiedSetup = null), 1500);
    } catch {
      // クリップボードが使えない場合は何もしない（画面に表示されているので手でコピーできる）
    }
  }

  async addFiles(files: Iterable<File>): Promise<void> {
    const notices: string[] = [];
    // 起動直後で状態が分からない時は画像も扱える前提で読み込む
    const vision = !this.isReady || this.visionEnabled;
    this.loadingFiles++;
    try {
      for (const file of files) {
        try {
          const { attachment, warnings } = await loadAttachment(file, { vision });
          if (attachment.kind === "image" && !vision) {
            notices.push(`${attachment.name}: 画像エンコーダが無効のため画像は送れません`);
            continue;
          }
          this.pending.push(attachment);
          notices.push(...warnings);
        } catch (e) {
          notices.push(e instanceof AttachmentError ? e.message : `${file.name}: 読み込みに失敗しました`);
        }
      }
    } finally {
      this.loadingFiles--;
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

    const question = this.messages[this.messages.length - 1];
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
    const signal: CancelSignal = { cancelled: false };
    this.signal = signal;

    try {
      // 1 回に収まらない PDF は、分割して読んだメモに置き換えてから送る。
      // 以前に中断して読み終えていない PDF も、ここで今の質問に沿って読む。
      const attachments = this.messages.slice(0, -1).flatMap((m) => m.attachments);
      for (const a of attachments) {
        if (a.kind !== "pdf" || a.digest !== undefined || fitsInOneChunk(a.pages)) continue;
        reply.state = "reading";
        a.digest = await readPdfInChunks(a.name, a.pages, a.totalPages, question.text, signal, (p) => {
          reply.progress = `${p.label} ${p.done + 1}/${p.total}`;
        });
      }
      reply.progress = undefined;
      reply.state = "encoding";

      const request = { messages: toWireMessages(this.messages.slice(0, -1)) };
      await analyzerService.analyze(request, (event) => this.handleEvent(reply, event));
    } catch (e) {
      reply.progress = undefined;
      if (e instanceof CancelledError) {
        reply.state = "cancelled";
      } else {
        reply.state = "error";
        reply.error = e instanceof Error ? e.message : String(e);
      }
    }
  }

  async cancel(): Promise<void> {
    if (!this.isRunning) return;
    this.signal.cancelled = true;
    await analyzerService.cancel();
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
