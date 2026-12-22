@echo off
setlocal
cd /d "%~dp0"
set "CARGO_TARGET_DIR=%CD%\target"
set "RUST_TARGET=x86_64-pc-windows-msvc"
where cargo.exe >nul 2>&1 || (
  echo Install Rust with the x64 MSVC toolchain and the Windows SDK.
  exit /b 1
)
cargo test --locked --release --target %RUST_TARGET% || exit /b 1
cargo build --locked --release --target %RUST_TARGET% --bin Minazuki || exit /b 1
set "OUT=target\payload"
if exist "%OUT%" rmdir /s /q "%OUT%"
mkdir "%OUT%\web" || exit /b 1
copy /y "target\%RUST_TARGET%\release\Minazuki.exe" "%OUT%\" >nul || exit /b 1
copy /y "dependencies\Rust-LICENSES.txt" "%OUT%\" >nul || exit /b 1
copy /y "dependencies\WebView2-*.txt" "%OUT%\" >nul || exit /b 1
xcopy "ui" "%OUT%\web\ui\" /I /E /Y /Q || exit /b 1
xcopy "wallpaper" "%OUT%\web\wallpaper\" /I /E /Y /Q || exit /b 1
echo Built the native x64 app in %OUT%.
set "NSIS=%ProgramFiles(x86)%\NSIS\makensis.exe"
if not exist "%NSIS%" set "NSIS=%ProgramFiles%\NSIS\makensis.exe"
if not exist "%NSIS%" (
  echo Install NSIS 3 to build the installer.
  exit /b 0
)
"%NSIS%" Setup.nsi || exit /b 1
exit /b 0
