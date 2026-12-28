; Une étape de plus à la fin de l'installation : proposer LibreHardwareMonitor, s'il n'est pas déjà là.
; Rien en mode silencieux. La vigie le lance par sa tâche planifiée : c'est donc elle qu'on cherche.

!macro CHERCHER_CAPTEURS
  nsExec::Exec 'schtasks.exe /query /tn LibreHardwareMonitor'
  Pop $R0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Push $R0
  Push $R1
  Push $R2
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
    !insertmacro CHERCHER_CAPTEURS
    ${If} $R0 != 0
      ${If} $LANGUAGE = ${LANG_FRENCH}
        StrCpy $R1 "Pour lire les températures, la vigie a besoin de LibreHardwareMonitor, un logiciel libre.$\r$\n$\r$\nL'installer maintenant ? Il démarrera avec Windows, en administrateur. Quand il demandera d'installer PawnIO, son pilote, répondez OK."
        StrCpy $R2 "LibreHardwareMonitor n'a pas pu être installé. La vigie, elle, est bien installée.$\r$\n$\r$\nOuvrir la page qui explique comment l'installer à la main ?"
      ${Else}
        StrCpy $R1 "To read temperatures, Vigie needs LibreHardwareMonitor, a free and open-source program.$\r$\n$\r$\nInstall it now? It will start with Windows, as administrator. When it asks to install PawnIO, its driver, answer OK."
        StrCpy $R2 "LibreHardwareMonitor could not be installed. Vigie itself is installed.$\r$\n$\r$\nOpen the page that explains how to install it by hand (in French)?"
      ${EndIf}
      ${If} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION $R1 IDYES`
        InitPluginsDir
        File "/oname=$PLUGINSDIR\capteurs.ps1" "${TAURIDIR}\installateur\capteurs.ps1"
        ExecShellWait "runas" "powershell.exe" '-NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\capteurs.ps1"' SW_HIDE
        !insertmacro CHERCHER_CAPTEURS
        ${If} $R0 != 0
        ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONEXCLAMATION $R2 IDYES`
          ExecShell "open" "https://github.com/guyomen/my-3d-buddy-for-monitoring#librehardwaremonitor"
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Pop $R2
  Pop $R1
  Pop $R0
!macroend
