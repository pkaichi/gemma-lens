// Model 層: PDF のページを、1 回の推論に収まる大きさのチャンクに分ける
import type { PdfPage } from "./types";

export interface PdfChunk {
  from: number;
  to: number;
  text: string;
  images: string[];
}

/**
 * 1 チャンクの目安（トークン数の概算）。
 * コンテキスト 8192 からシステムプロンプト・指示文・出力分を引いて余裕を持たせた値。
 * 日本語は 1 文字 ≒ 1 トークン以下なので文字数で概算する。
 */
export const CHUNK_BUDGET = 4500;
/** 画像 1 枚あたりの概算トークン数（Gemma 4 の画像は最大 1120 トークン） */
export const IMAGE_COST = 1100;
const MAX_IMAGES_PER_CHUNK = 3;

const pageHeader = (n: number) => `--- p.${n} ---\n`;

export function pageCost(page: PdfPage): number {
  return page.text.length + (page.image ? IMAGE_COST : 0);
}

/** PDF 全体が分割せずに 1 回で読めるか */
export function fitsInOneChunk(pages: PdfPage[]): boolean {
  const cost = pages.reduce((sum, p) => sum + pageCost(p), 0);
  const images = pages.filter((p) => p.image).length;
  return cost <= CHUNK_BUDGET && images <= MAX_IMAGES_PER_CHUNK;
}

/** ページを結合したテキスト（ページ番号付き） */
export function pagesText(pages: PdfPage[]): string {
  return pages
    .filter((p) => 0 < p.text.length)
    .map((p) => pageHeader(p.number) + p.text)
    .join("\n\n");
}

/** 1 ページの文字が多すぎる時は、そのページを複数に分ける */
function splitLargePage(page: PdfPage): PdfPage[] {
  const limit = CHUNK_BUDGET - (page.image ? IMAGE_COST : 0);
  if (page.text.length <= limit) return [page];
  const parts: PdfPage[] = [];
  for (let start = 0; start < page.text.length; start += limit) {
    parts.push({ number: page.number, text: page.text.slice(start, start + limit), image: start === 0 ? page.image : undefined });
  }
  return parts;
}

export function chunkPages(pages: PdfPage[]): PdfChunk[] {
  const chunks: PdfChunk[] = [];
  let current: PdfPage[] = [];
  let cost = 0;

  const flush = () => {
    if (current.length === 0) return;
    chunks.push({
      from: current[0].number,
      to: current[current.length - 1].number,
      text: pagesText(current),
      images: current.flatMap((p) => (p.image ? [p.image] : [])),
    });
    current = [];
    cost = 0;
  };

  for (const page of pages.flatMap(splitLargePage)) {
    const c = pageCost(page);
    const images = current.filter((p) => p.image).length + (page.image ? 1 : 0);
    if (0 < current.length && (CHUNK_BUDGET < cost + c || MAX_IMAGES_PER_CHUNK < images)) flush();
    current.push(page);
    cost += c;
  }
  flush();
  return chunks.filter((c) => 0 < c.text.length || 0 < c.images.length);
}
