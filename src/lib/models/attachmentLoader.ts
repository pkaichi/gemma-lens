// Model 層: ブラウザの File を添付データに変換する
import { loadPdf, MAX_PDF_PAGES } from "./pdfLoader";
import type { Attachment } from "./types";

const MAX_IMAGE_BYTES = 20 * 1024 * 1024;
const MAX_TEXT_BYTES = 2 * 1024 * 1024;
const MAX_PDF_BYTES = 100 * 1024 * 1024;
const TEXT_EXTENSIONS = [
  "txt", "md", "markdown", "csv", "tsv", "json", "log", "xml", "html", "htm",
  "yaml", "yml", "toml", "ini", "rs", "ts", "js", "py", "c", "cpp", "h", "cs", "java", "go", "sql",
];
const IMAGE_TYPES = ["image/png", "image/jpeg", "image/webp", "image/bmp", "image/gif"];

export class AttachmentError extends Error {}

let nextId = 0;
const newId = () => `att-${Date.now()}-${nextId++}`;

function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot < 0 ? "" : name.slice(dot + 1).toLowerCase();
}

export function isImage(file: File): boolean {
  return IMAGE_TYPES.includes(file.type);
}

export function isPdf(file: File): boolean {
  return file.type === "application/pdf" || extensionOf(file.name) === "pdf";
}

export function isText(file: File): boolean {
  return file.type.startsWith("text/") || TEXT_EXTENSIONS.includes(extensionOf(file.name));
}

function readAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = () => reject(reader.error ?? new Error("read failed"));
    reader.readAsDataURL(file);
  });
}

export interface LoadOptions {
  /** 画像を扱えるか（false なら PDF のスキャンページは画像化しない） */
  vision: boolean;
}

export interface LoadResult {
  attachment: Attachment;
  /** 読み込めたが注意が必要な点 */
  warnings: string[];
}

async function loadPdfAttachment(file: File, name: string, options: LoadOptions): Promise<LoadResult> {
  if (MAX_PDF_BYTES < file.size) throw new AttachmentError(`${name}: PDF が大きすぎます (100MB まで)`);
  let content;
  try {
    content = await loadPdf(await file.arrayBuffer(), options.vision);
  } catch (e) {
    throw new AttachmentError(`${name}: PDF を読み込めません (${e instanceof Error ? e.message : String(e)})`);
  }
  const { pages, totalPages } = content;
  const warnings: string[] = [];
  if (pages.length < totalPages) {
    warnings.push(`${name}: 全 ${totalPages} ページのうち先頭 ${MAX_PDF_PAGES} ページだけを読みます`);
  }
  const unreadable = pages.filter((p) => p.text.length === 0 && !p.image).length;
  if (0 < unreadable) {
    warnings.push(`${name}: 文字のないページが ${unreadable} ページあります（画像エンコーダが無効のため読めません）`);
  }
  if (unreadable === pages.length) throw new AttachmentError(`${name}: 読み取れる内容がありません`);
  return {
    attachment: { id: newId(), kind: "pdf", name, size: file.size, pages, totalPages },
    warnings,
  };
}

export async function loadAttachment(file: File, options: LoadOptions): Promise<LoadResult> {
  const name = file.name || "clipboard";
  if (isPdf(file)) return loadPdfAttachment(file, name, options);
  if (isImage(file)) {
    if (MAX_IMAGE_BYTES < file.size) throw new AttachmentError(`${name}: 画像が大きすぎます (20MB まで)`);
    return { attachment: { id: newId(), kind: "image", name, size: file.size, dataUrl: await readAsDataUrl(file) }, warnings: [] };
  }
  if (isText(file)) {
    if (MAX_TEXT_BYTES < file.size) throw new AttachmentError(`${name}: テキストが大きすぎます (2MB まで)`);
    return { attachment: { id: newId(), kind: "document", name, size: file.size, content: await file.text() }, warnings: [] };
  }
  throw new AttachmentError(`${name}: 対応していない形式です`);
}
