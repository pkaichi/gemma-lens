// Model 層: 画面の会話履歴をエンジンへ送る形に変換する
import type { ChatMessage, WireMessage } from "./types";

/** 失敗して本文のない返信は履歴から除く（会話の文脈にならないため） */
export function toWireMessages(messages: ChatMessage[]): WireMessage[] {
  return messages
    .filter((m) => m.role === "user" || 0 < m.text.trim().length)
    .map((m) => ({
      role: m.role === "user" ? "user" : "model",
      text: m.text,
      images: m.attachments.flatMap((a) => (a.kind === "image" ? [a.dataUrl] : [])),
      documents: m.attachments.flatMap((a) => (a.kind === "document" ? [{ name: a.name, content: a.content }] : [])),
    }));
}
