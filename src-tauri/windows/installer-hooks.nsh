; Tauri の NSIS インストーラーに追加する処理（tauri.windows.conf.json の installerHooks）。
; スタートメニューの「Gemma Lens」フォルダに、モデルのダウンロード用スクリプトのショートカットを作る。
; アプリ本体のショートカットは Tauri が同じフォルダに作る（startMenuFolder）。
; アンインストール時は、後からダウンロードしたモデル（models\*.gguf）も消す。
; 残したい人のために確認ページを出し、「削除しない」にチェックした場合だけ残す。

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

; --- アンインストール時のモデルの扱い -------------------------------------------
; このファイルは Tauri のページ定義より前に読み込まれるので、ここで定義したページは
; アンインストーラーの最初のページになる（その次が Tauri の確認ページ）。
; Tauri の変数（$UpdateMode など）はまだ宣言されていないため、ページの関数では使わない。

!include nsDialogs.nsh

Var GemmaLensKeepModelsCheckbox
; 1 ならモデルを消す。ページを出さなかった場合（サイレント・パッシブ・自動更新）は空のままで、消さない
Var GemmaLensDeleteModels

UninstPage custom un.GemmaLensModelsPageShow un.GemmaLensModelsPageLeave

Function un.GemmaLensModelsPageShow
  ; 自動更新（/UPDATE）やパッシブ（/P）では確認できないので、ページを出さずモデルは残す
  ClearErrors
  ${GetOptions} $CMDLINE "/UPDATE" $0
  ${IfNot} ${Errors}
    Abort
  ${EndIf}
  ClearErrors
  ${GetOptions} $CMDLINE "/P" $0
  ${IfNot} ${Errors}
    Abort
  ${EndIf}
  ; モデルが無ければ聞くことがない
  ${IfNot} ${FileExists} "$INSTDIR\models\*.gguf"
    Abort
  ${EndIf}

  !insertmacro MUI_HEADER_TEXT "ダウンロードしたモデル" "アンインストール後もモデルを残すか選んでください。"
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 40u "「モデルのダウンロード」で追加したモデル（約 5GB）が次のフォルダにあります。$\r$\n通常はアプリと一緒に削除します。再インストールする予定がある場合は、残しておくとダウンロードし直さずに済みます。$\r$\n$\r$\n$INSTDIR\models"
  Pop $0
  ${NSD_CreateCheckbox} 0 52u 100% 12u "追加でダウンロードしたデータは削除しない"
  Pop $GemmaLensKeepModelsCheckbox
  nsDialogs::Show
FunctionEnd

Function un.GemmaLensModelsPageLeave
  ${NSD_GetState} $GemmaLensKeepModelsCheckbox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $GemmaLensDeleteModels 0
  ${Else}
    StrCpy $GemmaLensDeleteModels 1
  ${EndIf}
FunctionEnd

; Tauri がインストールしたファイルを消した後に、モデルとフォルダを消す。
; 利用者が自分で置いた別のファイルを巻き込まないよう、gguf と途中のファイル（.part）だけを消す
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $GemmaLensDeleteModels == 1
  ${AndIf} $UpdateMode <> 1
    Delete "$INSTDIR\models\*.gguf"
    Delete "$INSTDIR\models\*.part"
    RMDir "$INSTDIR\models"
    RMDir "$INSTDIR"
  ${EndIf}
!macroend
