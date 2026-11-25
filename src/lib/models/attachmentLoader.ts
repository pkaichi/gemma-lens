// Model 層: ブラウザの File を添付データに変換する
import type { Attachment } from "./types";

const MAX_IMAGE_BYTES = 20 * 1024 * 1024;
const MAX_TEXT_BYTES = 2 * 1024 * 1024;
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

export async function loadAttachment(file: File): Promise<Attachment> {
  const name = file.name || "clipboard";
  if (isImage(file)) {
    if (MAX_IMAGE_BYTES < file.size) throw new AttachmentError(`${name}: 画像が大きすぎます (20MB まで)`);
    return { id: newId(), kind: "image", name, size: file.size, dataUrl: await readAsDataUrl(file) };
  }
  if (isText(file)) {
    if (MAX_TEXT_BYTES < file.size) throw new AttachmentError(`${name}: テキストが大きすぎます (2MB まで)`);
    return { id: newId(), kind: "document", name, size: file.size, content: await file.text() };
  }
  throw new AttachmentError(`${name}: 対応していない形式です`);
}
