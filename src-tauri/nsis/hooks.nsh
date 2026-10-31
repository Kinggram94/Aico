; 卸载时勾选“删除应用数据”前，先删除内置技能（builtin- 前缀）与库哈希标记，
; 再把用户自己的技能、分类覆盖和技能启用状态备份到 BUNDLEID 目录之外。
; 内置技能属于安装包内容，不随备份恢复；下次安装会按当前版本重新播种（默认关闭）。
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    Delete "$LOCALAPPDATA\${BUNDLEID}\skills\builtin-*.md"
    Push $0
    Push $1
    FindFirst $0 $1 "$LOCALAPPDATA\${BUNDLEID}\skills\builtin-*"
    ${DoWhile} $1 != ""
      ${If} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\skills\$1\*.*"
        RMDir /r "$LOCALAPPDATA\${BUNDLEID}\skills\$1"
      ${EndIf}
      FindNext $0 $1
    ${Loop}
    FindClose $0
    Pop $1
    Pop $0
    Delete "$LOCALAPPDATA\${BUNDLEID}\skills\.aico-builtin-library.hash"
    Delete "$LOCALAPPDATA\${BUNDLEID}\skills\.aico-builtin-library-v1"

    CreateDirectory "$LOCALAPPDATA\AicoPreserved"
    nsExec::ExecToLog 'cmd /c xcopy /E /I /Y /Q "$LOCALAPPDATA\${BUNDLEID}\skills" "$LOCALAPPDATA\AicoPreserved\skills"'
    ${If} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\skill-overrides.json"
      CopyFiles /SILENT "$LOCALAPPDATA\${BUNDLEID}\skill-overrides.json" "$LOCALAPPDATA\AicoPreserved\skill-overrides.json"
    ${EndIf}
    ${If} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\config.json"
      CopyFiles /SILENT "$LOCALAPPDATA\${BUNDLEID}\config.json" "$LOCALAPPDATA\AicoPreserved\config.json"
    ${EndIf}
  ${EndIf}
!macroend
