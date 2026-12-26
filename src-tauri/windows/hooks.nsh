; Autorise le récepteur dans le pare-feu à l'installation (une seule demande administrateur),
; pour le réseau local seulement, que Windows le classe « Privé » ou « Public ».
!define FW_RULE "AirPlay Receiver (UxPlay)"

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall show rule name="${FW_RULE}"'
  Pop $0
  ${If} $0 != 0
    ExecShellWait "runas" "netsh" 'advfirewall firewall add rule name="${FW_RULE}" dir=in action=allow program="$INSTDIR\uxplay\bin\uxplay.exe" enable=yes profile=private,public remoteip=localsubnet' SW_HIDE
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ExecShellWait "runas" "netsh" 'advfirewall firewall delete rule name="${FW_RULE}"' SW_HIDE
  ${EndIf}
!macroend
