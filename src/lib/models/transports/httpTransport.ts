// ブラウザ: アプリが localhost で提供する HTTP API と通信する（src-tauri/src/server.rs）
import type { EngineStatus, StreamEvent } from "../types";
import type { AnalyzerTransport } from "./transport";

const API = "/api";

async function ensureOk(res: Response): Promise<Response> {
  if (res.ok) return res;
  const body = await res.text().catch(() => "");
  throw new Error(body || `HTTP ${res.status}`);
}

/** NDJSON (1 行 1 イベント) のレスポンスを読み、イベントごとにコールバックする。 */
async function readNdjson(body: ReadableStream<Uint8Array>, onLine: (line: string) => void): Promise<void> {
  const reader = body.getReader();
  // マルチバイト文字がチャンク境界で分割されても stream: true で正しく復元される
  const decoder = new TextDecoder();
  let buffer = "";
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    let newline = buffer.indexOf("\n");
    while (0 <= newline) {
      const line = buffer.slice(0, newline).trim();
      buffer = buffer.slice(newline + 1);
      if (0 < line.length) onLine(line);
      newline = buffer.indexOf("\n");
    }
  }
  buffer += decoder.decode();
  const rest = buffer.trim();
  if (0 < rest.length) onLine(rest);
}

export const httpTransport: AnalyzerTransport = {
  async getStatus() {
    const res = await ensureOk(await fetch(`${API}/status`));
    return (await res.json()) as EngineStatus;
  },

  async onStatus(callback) {
    // 切断されても EventSource が自動で再接続する
    const source = new EventSource(`${API}/status/stream`);
    source.onmessage = (e) => callback(JSON.parse(e.data) as EngineStatus);
    return () => source.close();
  },

  async analyze(request, onEvent) {
    const res = await ensureOk(
      await fetch(`${API}/analyze`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(request),
      }),
    );
    if (!res.body) throw new Error("レスポンスが空です");

    let finished = false;
    await readNdjson(res.body, (line) => {
      const event = JSON.parse(line) as StreamEvent;
      if (event.type === "done" || event.type === "error") finished = true;
      onEvent(event);
    });
    // 完了通知の前に接続が切れた場合（アプリ終了など）も画面を待機状態に戻す
    if (!finished) onEvent({ type: "error", message: "アプリとの接続が切れました" });
  },

  async cancel() {
    await ensureOk(await fetch(`${API}/cancel`, { method: "POST" }));
  },
};
