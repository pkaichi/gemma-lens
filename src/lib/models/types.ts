// Rust 側 (src-tauri/src/engine/types.rs) と対応する型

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

export interface AnalyzeRequest {
  system?: string;
  prompt: string;
  documents: DocumentPayload[];
  /** Base64 (data URL 可) */
  images: string[];
  maxTokens?: number;
  temperature?: number;
}

export type Attachment =
  | { id: string; kind: "image"; name: string; size: number; dataUrl: string }
  | { id: string; kind: "document"; name: string; size: number; content: string };

export interface RunStats {
  promptTokens: number;
  generatedTokens: number;
  elapsedMs: number;
  tokensPerSecond: number;
  cancelled: boolean;
}

export interface Preset {
  label: string;
  prompt: string;
}
