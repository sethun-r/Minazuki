@echo off
setlocal
cd /d "%~dp0"
if not exist "%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\clr.dll" (
  echo Install .NET Framework 4.8 on 64-bit Windows.
  exit /b 1
)
rem Restore pinned build tools locally. The installed app does not use NuGet.
call :Restore microsoft.net.compilers 3.11.0 e4a540a9cb41d15e6e1cc05fa2cadb847454df9ebe49d683cded2780506ef880 csc || exit /b 1
call :Restore microsoft.windows.sdk.contracts 10.0.19041.1 7dc674587605f02b0b22266071834dd6e23efaeed0d615c2a7f1c2601c18698d sdk || exit /b 1
call :Restore microsoft.netframework.referenceassemblies.net48 1.0.3 8a7e348538e7eb91351696911689f49e3d4f63f8bab517432bbe159b8b1104a2 fx || exit /b 1
set "CSC=.build\csc\tools\csc.exe"
set "REF=.build\fx\build\.NETFramework\v4.8"
set "SDK=.build\sdk\ref\netstandard2.0"
set "FLAGS=/nologo /langversion:5 /codepage:65001 /noconfig /nostdlib /platform:x64 /optimize+ /r:%REF%\mscorlib.dll /r:%REF%\System.dll /r:%REF%\System.Core.dll /r:%REF%\System.Web.Extensions.dll /r:%REF%\System.IO.Compression.dll"
set "APPREF=/r:%REF%\System.Windows.Forms.dll /r:%REF%\Accessibility.dll /r:%REF%\System.Management.dll /r:%REF%\System.Drawing.dll /r:%REF%\System.Xml.dll /r:%REF%\System.Net.Http.dll /r:dependencies\Microsoft.Web.WebView2.Core.dll /r:dependencies\Microsoft.Web.WebView2.WinForms.dll /r:dependencies\NAudio.Core.dll /r:dependencies\NAudio.Wasapi.dll"
set "WINRT=/r:%REF%\Facades\System.Runtime.dll /r:%REF%\Facades\System.Runtime.InteropServices.WindowsRuntime.dll /r:%REF%\Facades\netstandard.dll /r:%SDK%\Windows.Foundation.FoundationContract.winmd /r:%SDK%\Windows.Foundation.UniversalApiContract.winmd"
if not exist "payload" mkdir "payload"
if not exist "payload\web" mkdir "payload\web"
if not exist "payload\runtimes\win-x64\native" mkdir "payload\runtimes\win-x64\native"
copy /y "dependencies\Microsoft.Web.WebView2.*.dll" "payload\" >nul || exit /b 1
copy /y "dependencies\WebView2Loader.dll" "payload\runtimes\win-x64\native\" >nul || exit /b 1
copy /y "dependencies\WebView2-*.txt" "payload\" >nul || exit /b 1
copy /y "dependencies\NAudio*" "payload\" >nul || exit /b 1
copy /y "app\Minazuki.exe.config" "payload\" >nul || exit /b 1
xcopy "ui" "payload\web\ui\" /I /E /Y /Q || exit /b 1
xcopy "wallpaper" "payload\web\wallpaper\" /I /E /Y /Q || exit /b 1
"%CSC%" %FLAGS% %APPREF% %WINRT% /target:winexe /win32manifest:app\Minazuki.manifest /win32icon:app\Minazuki.ico /out:payload\Minazuki.exe app\*.cs || exit /b 1
"%CSC%" %FLAGS% /target:exe /out:tests\Profiles.exe tests\Profiles.cs app\Model.cs app\Library.cs || exit /b 1
tests\Profiles.exe || exit /b 1
"%CSC%" %FLAGS% /target:exe /out:payload\LibraryTests.exe /r:payload\Minazuki.exe tests\LibraryTests.cs || exit /b 1
payload\LibraryTests.exe || exit /b 1
del payload\LibraryTests.exe
"%CSC%" %FLAGS% /target:exe /out:tests\MouseTests.exe tests\MouseTests.cs app\MouseRoute.cs app\Library.cs || exit /b 1
tests\MouseTests.exe || exit /b 1
"%CSC%" %FLAGS% %APPREF% %WINRT% /target:exe /main:MusicTests /out:payload\MusicTests.exe tests\MusicTests.cs app\*.cs || exit /b 1
payload\MusicTests.exe || exit /b 1
del payload\MusicTests.exe
echo App built in the payload folder.
set "NSIS=%ProgramFiles(x86)%\NSIS\makensis.exe"
if not exist "%NSIS%" set "NSIS=%ProgramFiles%\NSIS\makensis.exe"
if exist "%NSIS%" (
  "%NSIS%" Setup.nsi || exit /b 1
) else (
  echo To also rebuild the installer, install NSIS 3 and rerun this file.
)
exit /b 0

:Restore
if exist ".build\%4\%2.ok" exit /b 0
if not exist ".build" mkdir ".build"
echo Restoring %1 %2
powershell.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $zip='.build\%4.zip'; $dest='.build\%4'; Invoke-WebRequest -UseBasicParsing 'https://api.nuget.org/v3-flatcontainer/%1/%2/%1.%2.nupkg' -OutFile $zip; if((Get-FileHash $zip -Algorithm SHA256).Hash -ne '%3'){throw 'Package checksum mismatch'}; if(Test-Path $dest){Remove-Item $dest -Recurse -Force}; Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory((Resolve-Path $zip).Path,(Join-Path $PWD $dest)); New-Item -Path ($dest+'\%2.ok') -ItemType File | Out-Null; Remove-Item $zip" || exit /b 1
exit /b 0
