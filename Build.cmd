@echo off
setlocal
cd /d "%~dp0"
set "CSC=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" (
  echo Install .NET Framework 4.8 on 64-bit Windows.
  exit /b 1
)
if not exist "payload" mkdir "payload"
if not exist "payload\web" mkdir "payload\web"
if not exist "payload\runtimes\win-x64\native" mkdir "payload\runtimes\win-x64\native"
copy /y "dependencies\Microsoft.Web.WebView2.*.dll" "payload\" >nul || exit /b 1
copy /y "dependencies\WebView2Loader.dll" "payload\runtimes\win-x64\native\" >nul || exit /b 1
copy /y "dependencies\WebView2-*.txt" "payload\" >nul || exit /b 1
copy /y "app\Minazuki.exe.config" "payload\" >nul || exit /b 1
xcopy "ui" "payload\web\ui\" /I /E /Y /Q || exit /b 1
xcopy "wallpaper" "payload\web\wallpaper\" /I /E /Y /Q || exit /b 1
"%CSC%" /nologo /codepage:65001 /target:winexe /platform:x64 /optimize+ /win32manifest:app\Minazuki.manifest /win32icon:app\Minazuki.ico /out:payload\Minazuki.exe /r:System.dll /r:System.Core.dll /r:System.Windows.Forms.dll /r:Accessibility.dll /r:System.Management.dll /r:System.IO.Compression.dll /r:System.Web.Extensions.dll /r:System.Drawing.dll /r:System.Xml.dll /r:dependencies\Microsoft.Web.WebView2.Core.dll /r:dependencies\Microsoft.Web.WebView2.WinForms.dll app\*.cs || exit /b 1
"%CSC%" /nologo /codepage:65001 /target:exe /out:tests\Profiles.exe /r:System.Web.Extensions.dll /r:System.IO.Compression.dll tests\Profiles.cs app\Model.cs app\Library.cs || exit /b 1
tests\Profiles.exe || exit /b 1
"%CSC%" /nologo /codepage:65001 /target:exe /platform:x64 /out:payload\LibraryTests.exe /r:payload\Minazuki.exe /r:System.Web.Extensions.dll /r:System.IO.Compression.dll tests\LibraryTests.cs || exit /b 1
payload\LibraryTests.exe || exit /b 1
del payload\LibraryTests.exe
"%CSC%" /nologo /codepage:65001 /target:exe /out:tests\MouseTests.exe /r:System.Web.Extensions.dll /r:System.IO.Compression.dll tests\MouseTests.cs app\MouseRoute.cs app\Library.cs || exit /b 1
tests\MouseTests.exe || exit /b 1
echo App built in the payload folder.
set "NSIS=%ProgramFiles(x86)%\NSIS\makensis.exe"
if not exist "%NSIS%" set "NSIS=%ProgramFiles%\NSIS\makensis.exe"
if exist "%NSIS%" (
  "%NSIS%" Setup.nsi || exit /b 1
) else (
  echo To also rebuild the installer, install NSIS 3 and rerun this file.
)
endlocal
