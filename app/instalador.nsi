; Um instalador para os dois papéis. Gere com instalador.cmd, na raiz.
; Sem janelas: Lince-setup.exe /S /TECNICO=1   ou   /S /CONVITE="NOME CHAVE"
; /ABRIR é de quem atualiza pelo app: espera o Lince sair e, no fim, abre de novo.
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh

!define EXE "..\target\release\lince.exe"
!getdllversion "${EXE}" V_
!define VERSAO "${V_1}.${V_2}.${V_3}"
!define DESINSTALAR "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lince"

Name "Lince"
BrandingText "Lince ${VERSAO}"
OutFile "..\target\release\Lince_${VERSAO}_x64-setup.exe"
InstallDir "$PROGRAMFILES64\Lince"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
VIProductVersion "${VERSAO}.0"
VIAddVersionKey "ProductName" "Lince"
VIAddVersionKey "FileDescription" "Instalador do Lince"
VIAddVersionKey "FileVersion" "${VERSAO}"
VIAddVersionKey "ProductVersion" "${VERSAO}"
VIAddVersionKey "LegalCopyright" ""

; Para assinar: a primeira passada deixa o desinstalador em target\release, e a segunda, com /DASSINADO, leva o já assinado.
!ifndef ASSINADO
  !uninstfinalize 'cmd /c copy /y "%1" "..\target\release\uninstall.exe" >nul'
!endif

Var Tecnico  ; 1 no PC do técnico
Var Convite  ; "NOME CHAVE", copiado da tela Adicionar PC
Var Reabrir  ; 1 com /ABRIR
Var Saida    ; o que o agente respondeu
Var CaixaTecnico
Var CampoConvite
Var TextoConvite
Var AjudaConvite

!define MUI_ICON "icons\lince.ico"
!define MUI_UNICON "icons\lince.ico"
!define MUI_ABORTWARNING
Page custom PaginaPapel SairDoPapel
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "Lince instalado"
!define MUI_FINISHPAGE_TEXT "$Saida"
!define MUI_FINISHPAGE_TEXT_LARGE
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o Lince"
!define MUI_FINISHPAGE_RUN_FUNCTION Abrir
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

; O instalador roda como administrador; pelo Explorer o app abre como a pessoa.
Function Abrir
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\lince.exe"'
FunctionEnd

; O agente escreve em UTF-8 e o nsExec lê como ANSI: desfaz para os acentos saírem certos.
Function Utf8
  System::Call 'kernel32::WideCharToMultiByte(i 0, i 0, w "$Saida", i -1, @r1, i 1024, p 0, p 0)'
  System::Call 'kernel32::MultiByteToWideChar(i 65001, i 0, p r1, i -1, w .r2, i 1024)'
  StrCpy $Saida $2
FunctionEnd

; $R0 volta 1 se o agente está instalado.
; A pasta sem o serviço é uma atualização que falhou no meio: também conta, para o agente voltar ou sair inteiro.
!macro TemAgente
  nsExec::Exec '"$SYSDIR\sc.exe" query LinceAgente'
  Pop $R0
  ${If} $R0 == 0
  ${OrIf} ${FileExists} "$PROGRAMFILES64\Lince Agente\dados\*.*"
    StrCpy $R0 1
  ${Else}
    StrCpy $R0 0
  ${EndIf}
!macroend

; Não encerra o programa de ninguém: pede para fechar.
!macro EsperarFechar
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\lince.exe"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\lince.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "O Lince está aberto. Clique com o botão direito no ícone perto do relógio, escolha Sair e tente de novo." /SD IDCANCEL IDRETRY +3
      SetErrorLevel 2
      Abort
  ${Loop}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "O Lince precisa do Windows de 64 bits." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext all
  ; Reinstalar por cima mantém o papel.
  ReadRegDWORD $Tecnico HKLM "Software\Lince" "Tecnico"
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/TECNICO=" $1
  ${IfNot} ${Errors}
    StrCpy $Tecnico $1
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/ABRIR" $1
  ${IfNot} ${Errors}
    StrCpy $Reabrir 1
  ${EndIf}
  ${GetOptions} $0 "/CONVITE=" $Convite
  ${If} $Convite != ""
    StrCpy $Tecnico 0
  ${EndIf}
FunctionEnd

; Dando certo ou não, quem pediu a atualização volta a ter o Lince aberto. Sem /SD, a mensagem aparece mesmo com /S.
Function .onInstSuccess
  ${If} $Reabrir == 1
    Call Abrir
  ${EndIf}
FunctionEnd
Function .onInstFailed
  ${If} $Reabrir == 1
    MessageBox MB_OK|MB_ICONEXCLAMATION "O Lince não foi atualizado e continua na versão anterior. Ele pode estar aberto em outra conta deste PC: saia dele por lá e tente de novo."
    Call Abrir
  ${EndIf}
FunctionEnd

Function PaginaPapel
  !insertmacro MUI_HEADER_TEXT "Como este PC vai usar o Lince" "Dá para mudar depois, instalando de novo por cima."
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateCheckbox} 0 0 100% 12u "Este é o PC do &técnico"
  Pop $CaixaTecnico
  ${NSD_CreateLabel} 12u 14u 95% 20u "Mostra a saúde de todos os PCs aprovados e recebe os avisos. Libera a porta 4780 no firewall, só em rede particular ou de domínio."
  Pop $0
  ${NSD_CreateLabel} 0 46u 100% 10u "&Convite do técnico"
  Pop $TextoConvite
  ${NSD_CreateText} 0 57u 100% 13u "$Convite"
  Pop $CampoConvite
  ${NSD_CreateLabel} 0 74u 100% 28u "O técnico copia o convite na tela Adicionar PC e cola aqui. Com ele, este PC passa a enviar a saúde das peças, o uso e os travamentos. Em branco, o Lince só mostra os dados deste PC para quem usa ele."
  Pop $AjudaConvite
  ${If} $Tecnico == 1
    ${NSD_Check} $CaixaTecnico
  ${EndIf}
  ${NSD_OnClick} $CaixaTecnico MudarPapel
  Call MudarPapel
  nsDialogs::Show
FunctionEnd

Function MudarPapel
  Pop $0
  ${NSD_GetState} $CaixaTecnico $Tecnico
  StrCpy $1 ${SW_SHOW}
  ${If} $Tecnico == 1
    StrCpy $1 ${SW_HIDE}
  ${EndIf}
  ShowWindow $TextoConvite $1
  ShowWindow $CampoConvite $1
  ShowWindow $AjudaConvite $1
FunctionEnd

Function SairDoPapel
  ${NSD_GetState} $CaixaTecnico $Tecnico
  ${NSD_GetText} $CampoConvite $Convite
  ${If} $Tecnico == 1
    StrCpy $Convite ""
  ${EndIf}
  ; Quem copia costuma trazer um espaço junto.
  ${Do}
    StrCpy $0 $Convite 1 -1
    ${If} $0 != " "
      ${ExitDo}
    ${EndIf}
    StrCpy $Convite $Convite -1
  ${Loop}
  ${If} $Convite == ""
    Return
  ${EndIf}
  ; Nome, um espaço e 64 letras e números. O agente confere o resto.
  StrCpy $0 $Convite 1 -65
  StrLen $1 $Convite
  ${If} $0 != " "
  ${OrIf} $1 < 66
    MessageBox MB_ICONEXCLAMATION "O convite parece incompleto. Copie de novo na tela Adicionar PC, com o nome e a chave."
    Abort
  ${EndIf}
FunctionEnd

Section
  ${If} $Reabrir == 1
  ${AndIf} ${FileExists} "$INSTDIR\lince.exe"
    ${For} $1 1 60
      ClearErrors
      FileOpen $0 "$INSTDIR\lince.exe" a
      ${IfNot} ${Errors}
        FileClose $0
        ${ExitFor}
      ${EndIf}
      Sleep 500
    ${Next}
  ${EndIf}
  !insertmacro EsperarFechar
  SetOutPath $INSTDIR
  File "${EXE}"
  File "..\target\release\lince-agente.exe"
  File /oname=LICENCA.txt "..\LICENSE"
  !ifdef ASSINADO
    File "..\target\release\uninstall.exe"
  !else
    WriteUninstaller "$INSTDIR\uninstall.exe"
  !endif
  CreateShortcut "$SMPROGRAMS\Lince.lnk" "$INSTDIR\lince.exe"

  WriteRegStr HKLM "${DESINSTALAR}" "DisplayName" "Lince"
  WriteRegStr HKLM "${DESINSTALAR}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKLM "${DESINSTALAR}" "DisplayIcon" "$INSTDIR\lince.exe"
  WriteRegStr HKLM "${DESINSTALAR}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${DESINSTALAR}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${DESINSTALAR}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${DESINSTALAR}" "NoModify" 1
  WriteRegDWORD HKLM "${DESINSTALAR}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKLM "${DESINSTALAR}" "EstimatedSize" $0

  StrCpy $Saida "Só os dados deste PC aparecem no Lince."
  nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall delete rule name="Lince"'
  Pop $0
  ${If} $Tecnico == 1
    WriteRegDWORD HKLM "Software\Lince" "Tecnico" 1
    StrCpy $Saida "Este é o PC do técnico. Abra o Lince e use Adicionar PC para acompanhar os outros."
    ; Só o Lince, só a porta dele, e nunca em rede pública.
    nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall add rule name="Lince" dir=in action=allow protocol=TCP localport=4780 profile=private,domain program="$INSTDIR\lince.exe"'
    Pop $0
    ${If} $0 != 0
      StrCpy $Saida "Não consegui liberar a porta 4780 no firewall. O Lince abre, mas os outros PCs não vão conseguir enviar."
      SetErrorLevel 3
    ${EndIf}
  ${Else}
    WriteRegDWORD HKLM "Software\Lince" "Tecnico" 0
  ${EndIf}

  ; Sem convite, um agente que já estava aqui é atualizado e continua com o mesmo técnico.
  !insertmacro TemAgente
  ${If} $Convite != ""
  ${OrIf} $R0 == 1
    DetailPrint "Ligando o agente..."
    nsExec::ExecToStack '"$INSTDIR\lince-agente.exe" instalar $Convite'
    Pop $0
    Pop $Saida
    Call Utf8
    DetailPrint "$Saida"
    ${If} $0 != 0
      ; Quem clicou em Atualizar está na frente do PC: sem /SD, a mensagem aparece mesmo com /S.
      ${If} $Reabrir == 1
        MessageBox MB_ICONEXCLAMATION "O Lince foi atualizado, mas o agente deste PC não.$\r$\n$\r$\n$Saida"
      ${Else}
        MessageBox MB_ICONEXCLAMATION "O Lince foi instalado, mas este PC ainda não envia nada.$\r$\n$\r$\n$Saida" /SD IDOK
      ${EndIf}
      SetErrorLevel 3
    ${EndIf}
  ${EndIf}
  ; Na instalação sem janelas é aqui que se lê o código deste PC.
  FileOpen $0 "$INSTDIR\instalacao.txt" w
  FileWriteUTF16LE /BOM $0 "$Saida"
  FileClose $0
SectionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Section "Uninstall"
  !insertmacro EsperarFechar
  !insertmacro TemAgente
  ${If} $R0 == 1
    nsExec::ExecToLog '"$INSTDIR\lince-agente.exe" remover'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_ICONSTOP "Não consegui remover o agente. Nada mais foi apagado. Reinicie o PC e tente de novo." /SD IDOK
      SetErrorLevel 3
      Abort
    ${EndIf}
  ${EndIf}
  nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall delete rule name="Lince"'
  Pop $0
  Delete "$SMPROGRAMS\Lince.lnk"
  Delete "$INSTDIR\lince.exe"
  Delete "$INSTDIR\lince-agente.exe"
  Delete "$INSTDIR\LICENCA.txt"
  Delete "$INSTDIR\instalacao.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${DESINSTALAR}"
  DeleteRegKey HKLM "Software\Lince"
  ; O que o app grava ao rodar. shortcut: só limpa a conta que desinstala; se outras usarem, varrer HKU.
  DeleteRegKey HKCU "Software\Classes\lince"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\io.github.lince"
  DeleteRegKey HKCU "Software\Lince"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lince"
  SetShellVarContext current
  Delete "$LOCALAPPDATA\io.github.lince\uso.txt"
SectionEnd
