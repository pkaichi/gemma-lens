// Model 層: 設定の取得・保存（/config ページ用）
import type { AppSettings, Hardware } from "./types";

const URL = "/api/settings";

async function parse(res: Response): Promise<AppSettings> {
  if (!res.ok) throw new Error((await res.text().catch(() => "")) || `HTTP ${res.status}`);
  return (await res.json()) as AppSettings;
}

export const settingsService = {
  async get(): Promise<AppSettings> {
    return parse(await fetch(URL));
  },

  async save(settings: AppSettings): Promise<AppSettings> {
    return parse(
      await fetch(URL, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(settings),
      }),
    );
  },

  async reset(): Promise<AppSettings> {
    return parse(await fetch(URL, { method: "DELETE" }));
  },

  async hardware(): Promise<Hardware> {
    const res = await fetch("/api/hardware");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return (await res.json()) as Hardware;
  },
};
