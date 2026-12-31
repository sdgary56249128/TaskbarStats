@echo off
rem 用 Windows 內建的 C# 編譯器建置，不需安裝任何東西
set FW=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319
set OUT=%~1
if "%OUT%"=="" set OUT=%~dp0TaskbarStats.exe
"%FW%\csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /win32icon:"%~dp0TaskbarStats.ico" /win32manifest:"%~dp0app.manifest" /out:"%OUT%" /lib:"%FW%\WPF" /r:UIAutomationClient.dll,UIAutomationTypes.dll,WindowsBase.dll,System.dll,System.Core.dll,System.Drawing.dll,System.Windows.Forms.dll "%~dp0TaskbarStats.cs"
