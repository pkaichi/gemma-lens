import type { Preset } from "./types";

/** 入力欄の上に出すクイック返信 */
export const PRESETS: Preset[] = [
  { label: "画像を説明", prompt: "この画像に写っているものを詳しく説明してください。" },
  { label: "文字起こし", prompt: "画像に含まれる文字をすべて、レイアウトをなるべく保って書き起こしてください。" },
  { label: "要約", prompt: "添付の内容を3〜5行で要約してください。" },
  { label: "要点を抽出", prompt: "添付の内容から重要なポイントを箇条書きで抽出してください。" },
  { label: "表データ化", prompt: "画像または文書に含まれる表や数値をMarkdownの表に変換してください。" },
  { label: "英訳", prompt: "添付の内容を自然な英語に翻訳してください。" },
];

/** テキストなしで添付だけ送ったときの指示 */
export const DEFAULT_PROMPT = "添付された内容を解析してください。";
