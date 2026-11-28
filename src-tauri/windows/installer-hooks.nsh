; Tauri の NSIS インストーラーに追加する処理（tauri.windows.conf.json の installerHooks）。
; スタートメニューの「Gemma Lens」フォルダに、モデルのダウンロード用スクリプトのショートカットを作る。
; アプリ本体のショートカットは Tauri が同じフォルダに作る（startMenuFolder）。

!define GEMMA_LENS_FETCH_LNK "モデルのダウンロード.lnk"
; 作ったショートカットの場所。スタートメニューのフォルダ名はインストール時に変えられるので、
; アンインストール時に消せるよう記録しておく
!define GEMMA_LENS_FETCH_REG "GemmaLensFetchShortcut"

!macro NSIS_HOOK_POSTINSTALL
  ; 自動更新（/UPDATE）では作り直さない（フォルダ選択の画面が出ず、既定のフォルダに作ってしまうため）
  ${If} $UpdateMode <> 1
  ; インストール画面で「ショートカットを作成しない」を選んだ場合は作らない
  !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
    CreateDirectory "$SMPROGRAMS\$AppStartMenuFolder"
    ; ウィンドウが閉じて結果が読めなくならないよう -NoExit を付ける
    CreateShortcut "$SMPROGRAMS\$AppStartMenuFolder\${GEMMA_LENS_FETCH_LNK}" \
      "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" \
      '-NoProfile -NoExit -ExecutionPolicy Bypass -File "$INSTDIR\fetch-models.ps1" -Dest "$INSTDIR\models"' \
      "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" 0 SW_SHOWNORMAL "" \
      "Gemma Lens が使うモデル（約 5GB）をダウンロードします"
    WriteRegStr SHCTX "${UNINSTKEY}" "${GEMMA_LENS_FETCH_REG}" "$SMPROGRAMS\$AppStartMenuFolder\${GEMMA_LENS_FETCH_LNK}"
  !insertmacro MUI_STARTMENU_WRITE_END
  ${EndIf}
!macroend

; Tauri がアプリのショートカットを消してフォルダを消す（空なら）より前に消す
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "${GEMMA_LENS_FETCH_REG}"
    ${If} $0 != ""
      Delete "$0"
    ${EndIf}
  ${EndIf}
!macroend
