; Helios NSIS hooks (tauri.conf.json → bundle.windows.nsis.installerHooks).
; The branded installer (setup/) adds Helios to the user's startup programs ("Iniciar con Windows");
; uninstalling must take it out again, or Windows would try to start a program that is gone.

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Helios"
!macroend