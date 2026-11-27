// Model 層: 画面の会話履歴をエンジンへ送る形に変換する
import { pagesText } from "./pdfChunker";
import type { Attachment, ChatMessage, DocumentPayload, WireMessage } from "./types";

function attachmentImages(a: Attachment): string[] {
  if (a.kind === "image") return [a.dataUrl];
  if (a.kind === "pdf" && a.digest === undefined) return a.pages.flatMap((p) => (p.image ? [p.image] : []));
  return [];
}

function attachmentDocuments(a: Attachment): DocumentPayload[] {
  if (a.kind === "document") return [{ name: a.name, content: a.content }];
  if (a.kind !== "pdf") return [];
  if (a.digest !== undefined) {
    return [{ name: `${a.name}（分割して読んだメモ）`, content: `以下は PDF を分割して読み、各部分から抜き出したメモです。\n\n${a.digest}` }];
  }
  const text = pagesText(a.pages);
  return 0 < text.length ? [{ name: a.name, content: text }] : [];
}

/** 失敗して本文のない返信は履歴から除く（会話の文脈にならないため） */
export function toWireMessages(messages: ChatMessage[]): WireMessage[] {
  return messages
    .filter((m) => m.role === "user" || 0 < m.text.trim().length)
    .map((m) => ({
      role: m.role === "user" ? "user" : "model",
      text: m.text,
      images: m.attachments.flatMap(attachmentImages),
      documents: m.attachments.flatMap(attachmentDocuments),
    }));
}
