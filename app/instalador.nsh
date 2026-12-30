; Só o Destoa, só a porta dele, e nunca em rede pública.
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Destoa"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="Destoa" dir=in action=allow protocol=TCP localport=4780 profile=private,domain program="$INSTDIR\destoa.exe"'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Não consegui liberar a porta 4780 no firewall. O Destoa abre, mas os outros PCs não vão conseguir enviar." /SD IDOK
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec 'netsh advfirewall firewall delete rule name="Destoa"'
    Pop $0
    ; O que o próprio app grava ao rodar.
    DeleteRegKey HKCU "Software\Classes\destoa"
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\io.github.destoa"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Destoa"
  ${EndIf}
!macroend
