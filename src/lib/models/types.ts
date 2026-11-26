// Rust 側 (src-tauri/src/engine/types.rs, settings.rs) と対応する型

export type EngineStatus =
  | { state: "loading"; message: string }
  | { state: "ready"; modelName: string; vision: boolean }
  | { state: "error"; message: string };

export type StreamEvent =
  | { type: "started"; promptTokens: number }
  | { type: "token"; text: string }
  | { type: "done"; generatedTokens: number; elapsedMs: number; cancelled: boolean }
  | { type: "error"; message: string };

export interface DocumentPayload {
  name: string;
  content: string;
}

/** エンジンへ送る 1 発言 */
export interface WireMessage {
  role: "user" | "model";
  text: string;
  /** Base64 (data URL 可) */
  images: string[];
  documents: DocumentPayload[];
}

/** 生成パラメータはサーバー側の設定 (/config) が使われる */
export interface AnalyzeRequest {
  messages: WireMessage[];
}

export interface GenerationSettings {
  systemPrompt: string;
  temperature: number;
  maxTokens: number;
}

export type Attachment =
  | { id: string; kind: "image"; name: string; size: number; dataUrl: string }
  | { id: string; kind: "document"; name: string; size: number; content: string };

export interface RunStats {
  promptTokens: number;
  generatedTokens: number;
  elapsedMs: number;
  tokensPerSecond: number;
}

export type MessageState = "encoding" | "generating" | "done" | "cancelled" | "error";

export interface ChatMessage {
  id: string;
  role: "user" | "assistant";
  text: string;
  attachments: Attachment[];
  createdAt: number;
  state: MessageState;
  error?: string;
  stats?: RunStats;
}

export interface Preset {
  label: string;
  prompt: string;
}
