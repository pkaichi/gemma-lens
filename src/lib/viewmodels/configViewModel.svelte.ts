// ViewModel: 設定ページ (/config) の状態と操作
import { analyzerService } from "../models/analyzerService";
import { settingsService } from "../models/settingsService";
import type { EngineStatus, GenerationSettings } from "../models/types";

type Phase = "loading" | "idle" | "saving";

export class ConfigViewModel {
  status = $state<EngineStatus | null>(null);
  systemPrompt = $state("");
  temperature = $state(1.0);
  maxTokens = $state(1024);
  phase = $state<Phase>("loading");
  message = $state<{ kind: "ok" | "error"; text: string } | null>(null);

  /** 最後に読み込んだ・保存した値（変更の有無の判定用） */
  private saved = $state<GenerationSettings | null>(null);

  readonly isDirty = $derived(
    this.saved !== null &&
      (this.saved.systemPrompt !== this.systemPrompt.trim() ||
        this.saved.temperature !== this.temperature ||
        this.saved.maxTokens !== this.maxTokens),
  );
  readonly canSave = $derived(this.phase === "idle" && this.isDirty);

  async init(): Promise<void> {
    analyzerService
      .getStatus()
      .then((s) => (this.status = s))
      .catch(() => (this.status = null));
    await this.run(() => settingsService.get(), null);
  }

  async save(): Promise<void> {
    if (!this.canSave) return;
    const settings: GenerationSettings = {
      systemPrompt: this.systemPrompt,
      temperature: this.temperature,
      maxTokens: this.maxTokens,
    };
    await this.run(() => settingsService.save(settings), "保存しました。次の送信から反映されます。");
  }

  async reset(): Promise<void> {
    await this.run(() => settingsService.reset(), "初期値に戻しました。");
  }

  private async run(action: () => Promise<GenerationSettings>, success: string | null): Promise<void> {
    this.phase = "saving";
    try {
      this.apply(await action());
      this.message = success ? { kind: "ok", text: success } : null;
    } catch (e) {
      this.message = { kind: "error", text: `設定を読み書きできません: ${String(e)}` };
    } finally {
      this.phase = "idle";
    }
  }

  private apply(settings: GenerationSettings): void {
    this.saved = settings;
    this.systemPrompt = settings.systemPrompt;
    this.temperature = settings.temperature;
    this.maxTokens = settings.maxTokens;
  }
}
