// Model 層: 長い PDF を分割して順に読み、依頼に関係する内容をメモにまとめる
import { analyzerService } from "./analyzerService";
import { CHUNK_BUDGET, chunkPages } from "./pdfChunker";
import type { AnalyzeRequest, PdfPage } from "./types";

/** チャンクごとのメモの長さの上限（トークン） */
const NOTE_MAX_TOKENS = 400;
/** メモを統合するときの長さの上限（トークン） */
const MERGE_MAX_TOKENS = 700;
/** 抜き出し・統合は事実に忠実であるべきなので、ランダム性を無くす */
const EXTRACT_TEMPERATURE = 0;

export class CancelledError extends Error {
  constructor() {
    super("中断しました");
  }
}

export interface CancelSignal {
  cancelled: boolean;
}

export interface ReadProgress {
  done: number;
  total: number;
  label: string;
}

/** 1 回推論して、返信の全文を返す */
async function ask(request: AnalyzeRequest, signal: CancelSignal): Promise<string> {
  let text = "";
  let failure: string | null = null;
  let cancelled = false;
  await analyzerService.analyze(request, (event) => {
    if (event.type === "token") text += event.text;
    else if (event.type === "error") failure = event.message;
    else if (event.type === "done") cancelled = event.cancelled;
  });
  if (cancelled || signal.cancelled) throw new CancelledError();
  if (failure !== null) throw new Error(failure);
  return text.trim();
}

function userMessage(text: string, documents: { name: string; content: string }[], images: string[] = []) {
  return { role: "user" as const, text, images, documents };
}

/** メモがまとめて 1 回に収まるまで、まとまりごとに統合を繰り返す */
async function mergeNotes(
  name: string,
  question: string,
  notes: string[],
  signal: CancelSignal,
  onProgress: (p: ReadProgress) => void,
): Promise<string> {
  let current = notes;
  while (CHUNK_BUDGET < current.join("\n\n").length && 1 < current.length) {
    const groups: string[][] = [];
    let group: string[] = [];
    let size = 0;
    for (const note of current) {
      if (0 < group.length && CHUNK_BUDGET < size + note.length) {
        groups.push(group);
        group = [];
        size = 0;
      }
      group.push(note);
      size += note.length;
    }
    if (0 < group.length) groups.push(group);

    const merged: string[] = [];
    for (const [i, g] of groups.entries()) {
      if (signal.cancelled) throw new CancelledError();
      onProgress({ done: i, total: groups.length, label: "メモを整理しています" });
      const text =
        `以下は PDF「${name}」を分割して読んだメモです。依頼「${question}」に答えるのに必要な情報を失わないよう、` +
        "重複をまとめて簡潔に統合してください。ページ番号は残してください。";
      merged.push(
        await ask(
          {
            messages: [userMessage(text, [{ name: "メモ", content: g.join("\n\n") }])],
            maxTokens: MERGE_MAX_TOKENS,
            temperature: EXTRACT_TEMPERATURE,
          },
          signal,
        ),
      );
    }
    // 統合しても縮まらない場合に無限ループしないよう打ち切る
    if (merged.length === current.length) break;
    current = merged;
  }
  return current.join("\n\n");
}

/**
 * PDF をチャンクに分けて順に読み、依頼に関係する内容を抜き出したメモを返す。
 * メモは会話の文脈として残し、続けて質問しても読み直さない。
 */
export async function readPdfInChunks(
  name: string,
  pages: PdfPage[],
  totalPages: number,
  question: string,
  signal: CancelSignal,
  onProgress: (p: ReadProgress) => void,
): Promise<string> {
  const chunks = chunkPages(pages);
  const notes: string[] = [];

  for (const [i, chunk] of chunks.entries()) {
    if (signal.cancelled) throw new CancelledError();
    const range = chunk.from === chunk.to ? `p.${chunk.from}` : `p.${chunk.from}〜${chunk.to}`;
    onProgress({ done: i, total: chunks.length, label: `PDF を読んでいます（${range}）` });

    const text =
      `以下は PDF「${name}」（全 ${totalPages} ページ）の ${range} です。ユーザーの依頼は「${question}」です。\n` +
      "この部分から、依頼に答えるために必要な情報を事実に忠実に箇条書きで抜き出してください。" +
      "少しでも関係しそうな情報は省かずに含めてください。" +
      "明らかに無関係な内容しかない場合だけ「該当なし」とだけ答えてください。";
    const documents = 0 < chunk.text.length ? [{ name: `${name} ${range}`, content: chunk.text }] : [];
    const note = await ask(
      { messages: [userMessage(text, documents, chunk.images)], maxTokens: NOTE_MAX_TOKENS, temperature: EXTRACT_TEMPERATURE },
      signal,
    );
    if (!/^該当なし[。.]?$/.test(note)) notes.push(`【${range}】\n${note}`);
  }

  if (notes.length === 0) return "（依頼に関係する内容は見つかりませんでした）";
  return mergeNotes(name, question, notes, signal, onProgress);
}
