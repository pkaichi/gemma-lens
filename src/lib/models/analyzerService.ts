// Model 層: Rust 推論エンジンとの通信だけを担当する
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AnalyzeRequest, EngineStatus, StreamEvent } from "./types";

const STATUS_EVENT = "engine-status";

export const analyzerService = {
  getStatus(): Promise<EngineStatus> {
    return invoke<EngineStatus>("engine_status");
  },

  onStatus(callback: (status: EngineStatus) => void): Promise<UnlistenFn> {
    return listen<EngineStatus>(STATUS_EVENT, (e) => callback(e.payload));
  },

  /** 解析をキューに積む。結果は onEvent にストリーミングされる。 */
  async analyze(request: AnalyzeRequest, onEvent: (event: StreamEvent) => void): Promise<void> {
    const channel = new Channel<StreamEvent>();
    channel.onmessage = onEvent;
    await invoke("analyze", { request, onEvent: channel });
  },

  cancel(): Promise<void> {
    return invoke("cancel_analysis");
  },
};
