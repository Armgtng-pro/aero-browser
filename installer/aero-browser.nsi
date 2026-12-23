Unicode True
Name "Aero Browser"
OutFile "..\target\release\AeroBrowser-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Aero Browser"
RequestExecutionLevel user

Icon "..\assets\icon.ico"
UninstallIcon "..\assets\icon.ico"

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Aero Browser"
  SetOutPath "$INSTDIR"
  File "..\target\release\aero-browser.exe"
  File "..\assets\icon.ico"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Aero Browser"
  CreateShortcut "$SMPROGRAMS\Aero Browser\Aero Browser.lnk" "$INSTDIR\aero-browser.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\Aero Browser\Uninstall Aero Browser.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Aero Browser.lnk" "$INSTDIR\aero-browser.exe" "" "$INSTDIR\icon.ico"

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AeroBrowser" "DisplayName" "Aero Browser"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AeroBrowser" "UninstallString" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AeroBrowser" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AeroBrowser" "Publisher" "Aero Browser"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Aero Browser\Aero Browser.lnk"
  Delete "$SMPROGRAMS\Aero Browser\Uninstall Aero Browser.lnk"
  RMDir "$SMPROGRAMS\Aero Browser"
  Delete "$DESKTOP\Aero Browser.lnk"
  Delete "$INSTDIR\aero-browser.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AeroBrowser"
SectionEnd
