import type { Preset } from "./types";

export const DEFAULT_SYSTEM_PROMPT =
  "あなたは画像と文章を正確に解析するアシスタントです。日本語で、根拠に基づいて簡潔に回答してください。";

export const PRESETS: Preset[] = [
  { label: "画像を説明", prompt: "この画像に写っているものを詳しく説明してください。" },
  { label: "文字起こし (OCR)", prompt: "画像に含まれる文字をすべて、レイアウトをなるべく保って書き起こしてください。" },
  { label: "要約", prompt: "添付の内容を3〜5行で要約してください。" },
  { label: "要点を抽出", prompt: "添付の内容から重要なポイントを箇条書きで抽出してください。" },
  { label: "表データ化", prompt: "画像または文書に含まれる表や数値をMarkdownの表に変換してください。" },
  { label: "英訳", prompt: "添付の内容を自然な英語に翻訳してください。" },
];
