; Registra/remove o menu do botão direito (HKCU, sem administrador).
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\converto.exe" --register-shell'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$INSTDIR\converto.exe" --unregister-shell'
!macroend
