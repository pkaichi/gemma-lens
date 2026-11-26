// Model 層: 生成設定の取得・保存（/config ページ用。HTTP API のみ）
import type { GenerationSettings } from "./types";

const URL = "/api/settings";

async function parse(res: Response): Promise<GenerationSettings> {
  if (!res.ok) throw new Error((await res.text().catch(() => "")) || `HTTP ${res.status}`);
  return (await res.json()) as GenerationSettings;
}

export const settingsService = {
  async get(): Promise<GenerationSettings> {
    return parse(await fetch(URL));
  },

  async save(settings: GenerationSettings): Promise<GenerationSettings> {
    return parse(
      await fetch(URL, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(settings),
      }),
    );
  },

  async reset(): Promise<GenerationSettings> {
    return parse(await fetch(URL, { method: "DELETE" }));
  },
};
