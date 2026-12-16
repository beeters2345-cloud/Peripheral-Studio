; Peripheral Studio additions to Tauri's NSIS installer.
; Settings live in %APPDATA%\PeripheralStudio and caches in %LOCALAPPDATA%\PeripheralStudio,
; outside the install folder, so installs and updates never touch them.

!macro NSIS_HOOK_POSTUNINSTALL
  ; Only a real uninstall (not the uninstall step of an update) removes the login entry.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Peripheral Studio"
  ${EndIf}
  ; "Delete the application data" ticked on the uninstall page: remove settings, profiles,
  ; calibrations, extensions, backups and downloaded updates too.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$APPDATA\PeripheralStudio"
    RMDir /r "$LOCALAPPDATA\PeripheralStudio"
  ${EndIf}
!macroend
