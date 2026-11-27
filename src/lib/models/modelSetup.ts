// Model: モデルが無い時の案内（ダウンロード用スクリプトの実行コマンド）を組み立てる。

export interface ModelSetup {
  /** モデルを置くフォルダ（アプリが探す場所） */
  dir: string;
  /** モデル本体のファイル名 */
  file: string;
  /** Windows のパスか（案内するスクリプトを切り替える） */
  windows: boolean;
  /** 保存先を指定してダウンロード用スクリプトを実行するコマンド */
  command: string;
}

/** `C:\...` や `\\server\...` なら Windows のパス */
const isWindowsPath = (dir: string) => /^[A-Za-z]:[\\/]/.test(dir) || dir.startsWith("\\\\");

export function modelSetup(dir: string, file: string): ModelSetup {
  const windows = isWindowsPath(dir);
  const command = windows
    ? `powershell -ExecutionPolicy Bypass -File fetch-models.ps1 -Dest "${dir}"`
    : `bash fetch-models.sh '${dir.replaceAll("'", `'\\''`)}'`;
  return { dir, file, windows, command };
}
