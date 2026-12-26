!include nsDialogs.nsh
Var Missing
Var Failed
Var Option0
Var Option1
Var Option2
Var Option3
Var Option4
Var Option5

!macro NSIS_HOOK_PREFINISHPAGE
  Page custom OptionalPackages InstallPackages

Function OptionalPackages
  ${If} $PassiveMode == 1
  ${OrIf} $UpdateMode == 1
    Abort
  ${EndIf}
  ExecWait '"$INSTDIR\myriad-dl.exe" --missing-tools' $Missing
  ${If} $Missing <= 0
  ${OrIf} $Missing > 63
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Optional integrations" "Select the missing tools you want to install."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 24u "Selected packages download from their publishers. You can also install them later in Settings."
  Pop $0
  StrCpy $1 27
  StrCpy $Option0 0
  IntOp $0 $Missing & 1
  ${If} $0 != 0
    ${NSD_CreateCheckbox} 0 "$1u" 100% 14u "Patreon-DL (Node.js and npm required)"
    Pop $Option0
    IntOp $1 $1 + 16
  ${EndIf}
  StrCpy $Option1 0
  IntOp $0 $Missing & 2
  ${If} $0 != 0
    ${NSD_CreateCheckbox} 0 "$1u" 100% 14u "aria2"
    Pop $Option1
    IntOp $1 $1 + 16
  ${EndIf}
  StrCpy $Option2 0
  IntOp $0 $Missing & 4
  ${If} $0 != 0
    ${NSD_CreateCheckbox} 0 "$1u" 100% 14u "N_m3u8DL-RE"
    Pop $Option2
    IntOp $1 $1 + 16
  ${EndIf}
  StrCpy $Option3 0
  IntOp $0 $Missing & 8
  ${If} $0 != 0
    ${NSD_CreateCheckbox} 0 "$1u" 100% 14u "TwitchDownloaderCLI"
    Pop $Option3
    IntOp $1 $1 + 16
  ${EndIf}
  StrCpy $Option4 0
  IntOp $0 $Missing & 16
  ${If} $0 != 0
    ${NSD_CreateCheckbox} 0 "$1u" 100% 14u "Instaloader"
    Pop $Option4
    IntOp $1 $1 + 16
  ${EndIf}
  StrCpy $Option5 0
  IntOp $0 $Missing & 32
  ${If} $0 != 0
    ${NSD_CreateCheckbox} 0 "$1u" 100% 14u "spotDL (Spotify metadata)"
    Pop $Option5
    IntOp $1 $1 + 16
  ${EndIf}
  nsDialogs::Show
FunctionEnd
!macroend

!macro InstallTool number key
  ${If} $Option${number} != 0
    ${NSD_GetState} $Option${number} $0
    ${If} $0 == ${BST_CHECKED}
      ExecWait '"$INSTDIR\myriad-dl.exe" --install-missing ${key}' $0
      ${If} $0 != 0
        StrCpy $Failed "$Failed ${key}"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

Function InstallPackages
  StrCpy $Failed ""
  !insertmacro InstallTool 0 "patreon-dl"
  !insertmacro InstallTool 1 "aria2"
  !insertmacro InstallTool 2 "n_m3u8dl-re"
  !insertmacro InstallTool 3 "twitchdownloadercli"
  !insertmacro InstallTool 4 "instaloader"
  !insertmacro InstallTool 5 "spotdl"
  ${If} $Failed != ""
    MessageBox MB_OK|MB_ICONEXCLAMATION "Could not install:$Failed. Check Settings to retry."
  ${EndIf}
FunctionEnd
