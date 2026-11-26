// Model 層: 推論エンジンとの通信手段の共通インターフェース
import type { AnalyzeRequest, EngineStatus, StreamEvent } from "../types";

export type Unsubscribe = () => void;

export interface AnalyzerTransport {
  getStatus(): Promise<EngineStatus>;
  onStatus(callback: (status: EngineStatus) => void): Promise<Unsubscribe>;
  /** 解析を開始する。結果は onEvent にストリーミングされる。 */
  analyze(request: AnalyzeRequest, onEvent: (event: StreamEvent) => void): Promise<void>;
  cancel(): Promise<void>;
}
