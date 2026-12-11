@echo off
rem Builds LarpSwizz.exe with the C# compiler of the .NET Framework that comes with Windows.
set CSC=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe
if not exist "%CSC%" set CSC=%WINDIR%\Microsoft.NET\Framework\v4.0.30319\csc.exe
set OUT=%~1
if "%OUT%"=="" set OUT=%~dp0LarpSwizz.exe
set ICON=
if exist "%~dp0swizz.ico" set ICON=/win32icon:"%~dp0swizz.ico"
"%CSC%" /nologo /optimize+ /target:winexe /platform:anycpu %ICON% /out:"%OUT%" /r:System.dll /r:System.Core.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll /r:System.IO.Compression.dll /r:System.IO.Compression.FileSystem.dll "%~dp0LarpSwizz.cs"
