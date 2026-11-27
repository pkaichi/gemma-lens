// Rust 側 (src-tauri/src/engine/types.rs, settings.rs) と対応する型

export type EngineStatus =
  | { state: "loading"; message: string }
  | { state: "ready"; modelName: string; vision: boolean; gpu: string | null }
  | { state: "missingModel"; dir: string; file: string }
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
  /** 返信の長さをさらに絞る時だけ指定（設定値を超える値は無視される） */
  maxTokens?: number;
  /** 温度をさらに下げる時だけ指定（設定値を超える値は無視される） */
  temperature?: number;
}

export interface AppSettings {
  systemPrompt: string;
  temperature: number;
  maxTokens: number;
  /** GPU が使える場合は使う */
  useGpu: boolean;
}

/** このビルド・この PC で使える GPU */
export interface Hardware {
  /** 例: "NVIDIA GeForce RTX 5080 (CUDA)"。使えなければ null */
  gpu: string | null;
}

export interface PdfPage {
  number: number;
  text: string;
  /** 文字のないページ（スキャン）を画像化したもの (data URL) */
  image?: string;
}

export type Attachment =
  | { id: string; kind: "image"; name: string; size: number; dataUrl: string }
  | { id: string; kind: "document"; name: string; size: number; content: string }
  | {
      id: string;
      kind: "pdf";
      name: string;
      size: number;
      pages: PdfPage[];
      totalPages: number;
      /** 分割して読んだメモ。あれば以降の会話ではページ本体の代わりにこれを送る */
      digest?: string;
    };

export interface RunStats {
  promptTokens: number;
  generatedTokens: number;
  elapsedMs: number;
  tokensPerSecond: number;
}

export type MessageState = "reading" | "encoding" | "generating" | "done" | "cancelled" | "error";

export interface ChatMessage {
  id: string;
  role: "user" | "assistant";
  text: string;
  attachments: Attachment[];
  createdAt: number;
  state: MessageState;
  error?: string;
  stats?: RunStats;
  /** 長い PDF を分割して読んでいる間の進み具合 */
  progress?: string;
}

export interface Preset {
  label: string;
  prompt: string;
}
