# Minazuki

Minazuki is a Windows 11 x64 live wallpaper app. Assign a wallpaper to each ASUS power mode or use one across Silent, Performance and Turbo. It reads your current mode without changing your power plan or fan settings.

## Install or upgrade

1. Download [Minazuki-Setup.exe](Minazuki-Setup.exe?raw=1) or run the installer in the Windows package. The installer is unsigned.
2. Install over an older version to keep your settings and wallpaper library. Uninstalling first removes imported copies.
3. Open **Wallpapers → Add wallpaper**. Select an import, then choose **Use for all modes** or assign it to individual modes.
4. Close settings to leave the wallpaper running. The tray menu includes pause, restart and exit.

Requires .NET Framework 4.8, [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) and a WebGL 2 capable driver for the built-in scene. The wallpaper uses the primary display.

## Mouse interaction in 1.2

Select an imported wallpaper under **Wallpapers** to see **Mouse interaction**. Each import has its own switch, enabled by default, including older imports. Turning it off takes effect immediately in the preview and on the desktop. The built-in Minazuki scene always ignores the mouse and follows your power mode.

- Interactive web wallpapers can respond to movement, primary clicks and drags on empty desktop space. Windows still handles its normal icon selection and desktop gestures.
- Right-click remains available to Explorer. The desktop wallpaper receives no keyboard input.
- Images and videos play normally. The switch does not add actions to files that have none.

To check input, import [Mouse-Test.web](examples/Mouse-Test.web) and try the preview. Apply it, then move the mouse over empty desktop space, click and drag. A ring follows the pointer and the counter updates. Turn the switch off and try again.

## Import formats

Use a self-contained HTML file or ZIP with the web page and its local assets. A `.web` file can contain either format. Web wallpapers run offline in isolated frames. Projects that depend on online resources, proprietary engine APIs or executable plugins may need changes.

The app also supports MP4, M4V, WebM, GIF, WebP, PNG, APNG and JPEG. Codec availability depends on Windows and WebView2.

## Build and test

Run `Build.cmd` on x64 Windows to build the app and run the C# tests. Install NSIS 3 to also rebuild the installer. See [Development.md](Development.md) for the browser tests and [Readme.txt](Readme.txt) for setup, power detection and troubleshooting.

The built-in scene adapts the supplied Unohana Minazuki ASCII web wallpaper. Microsoft WebView2 SDK files are distributed with the [license](dependencies/WebView2-LICENSE.txt) and [notices](dependencies/WebView2-NOTICE.txt).
