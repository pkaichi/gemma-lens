// ViewModel: 画面の状態と操作をまとめる。View はこのクラスの状態を表示し、メソッドを呼ぶだけ。
import { analyzerService } from "../models/analyzerService";
import { AttachmentError, loadAttachment } from "../models/attachmentLoader";
import { DEFAULT_SYSTEM_PROMPT, PRESETS } from "../models/presets";
import type { Attachment, EngineStatus, Preset, RunStats, StreamEvent } from "../models/types";

type Stage = "idle" | "encoding" | "generating";

export class AnalyzerViewModel {
  // --- 状態 ---
  status = $state<EngineStatus>({ state: "loading", message: "エンジンに接続しています…" });
  attachments = $state<Attachment[]>([]);
  prompt = $state("");
  systemPrompt = $state(DEFAULT_SYSTEM_PROMPT);
  temperature = $state(1.0);
  maxTokens = $state(1024);
  output = $state("");
  stage = $state<Stage>("idle");
  stats = $state<RunStats | null>(null);
  error = $state<string | null>(null);
  notices = $state<string[]>([]);

  readonly presets: Preset[] = PRESETS;

  // --- 派生状態 ---
  readonly isReady = $derived(this.status.state === "ready");
  readonly visionEnabled = $derived(this.status.state === "ready" && this.status.vision);
  readonly isRunning = $derived(this.stage !== "idle");
  readonly images = $derived(this.attachments.filter((a) => a.kind === "image"));
  readonly documents = $derived(this.attachments.filter((a) => a.kind === "document"));
  readonly canAnalyze = $derived(
    this.isReady && !this.isRunning && (0 < this.prompt.trim().length || 0 < this.attachments.length),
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
          notices.push(`${attachment.name}: 画像エンコーダが無効のため画像は解析できません`);
          continue;
        }
        this.attachments.push(attachment);
      } catch (e) {
        notices.push(e instanceof AttachmentError ? e.message : `${file.name}: 読み込みに失敗しました`);
      }
    }
    this.notices = notices;
  }

  removeAttachment(id: string): void {
    this.attachments = this.attachments.filter((a) => a.id !== id);
  }

  clearAttachments(): void {
    this.attachments = [];
  }

  applyPreset(preset: Preset): void {
    this.prompt = preset.prompt;
  }

  async analyze(): Promise<void> {
    if (!this.canAnalyze) return;

    this.output = "";
    this.error = null;
    this.stats = null;
    this.notices = [];
    this.stage = "encoding";

    const prompt = this.prompt.trim() || "添付された内容を解析してください。";
    try {
      await analyzerService.analyze(
        {
          system: this.systemPrompt,
          prompt,
          images: this.images.map((a) => a.dataUrl),
          documents: this.documents.map((a) => ({ name: a.name, content: a.content })),
          maxTokens: this.maxTokens,
          temperature: this.temperature,
        },
        (event) => this.handleEvent(event),
      );
    } catch (e) {
      this.error = String(e);
      this.stage = "idle";
    }
  }

  async cancel(): Promise<void> {
    if (this.isRunning) await analyzerService.cancel();
  }

  async copyOutput(): Promise<void> {
    if (0 < this.output.length) await navigator.clipboard.writeText(this.output);
  }

  private handleEvent(event: StreamEvent): void {
    switch (event.type) {
      case "started":
        this.promptTokens = event.promptTokens;
        this.stage = "generating";
        break;
      case "token":
        this.output += event.text;
        break;
      case "done": {
        const seconds = event.elapsedMs / 1000;
        this.stats = {
          promptTokens: this.promptTokens,
          generatedTokens: event.generatedTokens,
          elapsedMs: event.elapsedMs,
          tokensPerSecond: 0 < seconds ? event.generatedTokens / seconds : 0,
          cancelled: event.cancelled,
        };
        this.stage = "idle";
        break;
      }
      case "error":
        this.error = event.message;
        this.stage = "idle";
        break;
    }
  }
}
