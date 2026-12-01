; Easy-AgentHub NSIS 安装钩子：随主程序一并打包安装 easy-agenthub-cli.exe

!macro NSIS_HOOK_POSTINSTALL
  SetOutPath "$INSTDIR"
  File /nonfatal "..\..\easy-agenthub-cli.exe"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\easy-agenthub-cli.exe"
!macroend
