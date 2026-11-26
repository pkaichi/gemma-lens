// Model 層: 推論エンジンとの通信窓口。
// アプリ（タスクトレイ常駐）が localhost で提供する HTTP API を使う。
import { httpTransport } from "./transports/httpTransport";
import type { AnalyzerTransport } from "./transports/transport";

export const analyzerService: AnalyzerTransport = httpTransport;
