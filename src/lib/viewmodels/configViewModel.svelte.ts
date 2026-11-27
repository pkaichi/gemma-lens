// ViewModel: 設定ページ (/config) の状態と操作
import { analyzerService } from "../models/analyzerService";
import { settingsService } from "../models/settingsService";
import type { AppSettings, EngineStatus, Hardware } from "../models/types";

type Phase = "loading" | "idle" | "saving";

export class ConfigViewModel {
  status = $state<EngineStatus | null>(null);
  hardware = $state<Hardware>({ gpu: null });
  systemPrompt = $state("");
  temperature = $state(1.0);
  maxTokens = $state(1024);
  useGpu = $state(true);
  phase = $state<Phase>("loading");
  message = $state<{ kind: "ok" | "error"; text: string } | null>(null);

  /** 最後に読み込んだ・保存した値（変更の有無の判定用） */
  private saved = $state<AppSettings | null>(null);

  readonly isDirty = $derived(
    this.saved !== null &&
      (this.saved.systemPrompt !== this.systemPrompt.trim() ||
        this.saved.temperature !== this.temperature ||
        this.saved.maxTokens !== this.maxTokens ||
        this.saved.useGpu !== this.useGpu),
  );
  readonly canSave = $derived(this.phase === "idle" && this.isDirty);
  /** GPU 対応ビルドで、GPU が見つかっている */
  readonly gpuAvailable = $derived(this.hardware.gpu !== null);
  /** 実際に GPU で動いているか（読み込み中・エラー時は null） */
  readonly runningOnGpu = $derived(this.status?.state === "ready" ? this.status.gpu !== null : null);
  /** GPU を使う設定なのに CPU で動いている（GPU のメモリ不足などで CPU に切り替えた） */
  readonly fellBackToCpu = $derived(
    this.gpuAvailable && this.saved?.useGpu === true && this.runningOnGpu === false,
  );

  /** 画面表示時に呼ぶ。戻り値の関数で購読を解除する。 */
  init(): () => void {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    // モデルの読み込み直しの進み具合を表示するため、状態の変化を受け取り続ける
    analyzerService
      .onStatus((s) => (this.status = s))
      .then((fn) => (disposed ? fn() : (unlisten = fn)));
    settingsService
      .hardware()
      .then((h) => (this.hardware = h))
      .catch(() => {});
    void this.run(() => settingsService.get(), null);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  async save(): Promise<void> {
    if (!this.canSave) return;
    const gpuChanged = this.saved?.useGpu !== this.useGpu;
    const settings: AppSettings = {
      systemPrompt: this.systemPrompt,
      temperature: this.temperature,
      maxTokens: this.maxTokens,
      useGpu: this.useGpu,
    };
    const success =
      gpuChanged && this.gpuAvailable
        ? "保存しました。モデルを読み込み直しています（実行中の解析があれば、終わってから切り替わります）。"
        : "保存しました。次の送信から反映されます。";
    await this.run(() => settingsService.save(settings), success);
  }

  async reset(): Promise<void> {
    await this.run(() => settingsService.reset(), "初期値に戻しました。");
  }

  private async run(action: () => Promise<AppSettings>, success: string | null): Promise<void> {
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

  private apply(settings: AppSettings): void {
    this.saved = settings;
    this.systemPrompt = settings.systemPrompt;
    this.temperature = settings.temperature;
    this.maxTokens = settings.maxTokens;
    this.useGpu = settings.useGpu;
  }
}
