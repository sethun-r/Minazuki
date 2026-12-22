# Minazuki v2.0.0

Minazuki is a Windows 11 x64 live wallpaper app. Assign a wallpaper to each ASUS power mode or use one across Silent, Performance and Turbo. It reads your current mode without changing your power plan or fan settings.

The Windows host is written in Rust. It uses native Win32 windows, Windows media sessions and WASAPI loopback. The existing settings page and wallpaper renderer still run in WebView2.

## Install or upgrade

1. Download [Minazuki-Setup.exe](https://github.com/sethun-r/Minazuki/releases/download/v2.0.0/Minazuki-Setup.exe) or run the installer in the Windows package. The installer is unsigned.
2. Install v2.0.0 directly over the previous version to keep your settings and wallpaper library. If v1.1 shows only a tray icon, the installer can close that copy. Uninstalling first removes imported copies.
3. Open **Wallpapers → Add wallpaper**. Select an import, then choose **Use for all modes** or assign it to individual modes.
4. Close settings to leave the wallpaper running. The tray menu includes pause, restart and exit.

Requires [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) and a WebGL 2 capable driver for the built-in scene. The wallpaper uses the primary display.

## Cosmo Media Player Pro v1.02

1. Open Minazuki v2.0.0. The original v1 installer displayed 1.2.0 internally and can also be upgraded in place.
2. Choose **Wallpapers → Add wallpaper**, select the original [Cosmo Media Player Pro v1.02 ZIP](https://www.desktophut.com/cosmo-media-player-pro-v102-live-wallpaper-0ezf) and select **Use for all modes**. The wallpaper is a separate download. Existing unmodified imports are recognized when Minazuki starts.
3. Play music in an app that appears in Windows media controls. **Windows media** is on by default for this package. The wallpaper shows song details, album art and playback progress when the player provides them. The equalizer reacts to audio on the default Windows playback device. Use your music app to control playback.
4. Click the gear in the wallpaper to customize its appearance. The preview and desktop share these settings. Keep **Mouse interaction** on to use the gear.
5. For synchronized lyrics, enable **Online lyrics** in Minazuki and keep karaoke lyrics on in Cosmo. Online lookup sends the song title and artist to LRCLIB. It starts off. A timed match may be unavailable for some songs.

The media connection is limited to the recognized v1.02 files. A renamed or nested ZIP works. A modified script or a different wallpaper version may open as a regular web wallpaper. Turn **Windows media** off to stop sharing playback with this import. Minazuki processes output levels locally, never uses the microphone and saves no audio.

## Mouse interaction

Select an imported wallpaper under **Wallpapers** to see **Mouse interaction**. Each import has its own switch, enabled by default, including older imports. Turning it off takes effect immediately in the preview and on the desktop. The built-in Minazuki scene always ignores the mouse and follows your power mode.

- Interactive web wallpapers can respond to movement, primary clicks, wheel scrolling and drags on empty desktop space. Windows still handles its normal icon selection and desktop gestures.
- Right-click remains available to Explorer. The desktop wallpaper receives no keyboard input.
- Images and videos play normally. The switch does not add actions to files that have none.

To check input, import [Mouse-Test.web](examples/Mouse-Test.web) and try the preview. Apply it, then move the mouse over empty desktop space, click and drag. A ring follows the pointer and the counter updates. Turn the switch off and try again.

## Import formats

Use a self-contained HTML file or ZIP with the web page and its local assets. A `.web` file can contain either format. Web wallpapers run in isolated frames with no direct network access. Cosmo’s optional lyrics lookup runs through Minazuki. Projects that depend on online resources, proprietary engine APIs or executable plugins may need changes.

The app also supports MP4, M4V, WebM, GIF, WebP, PNG, APNG and JPEG. Codec availability depends on Windows and WebView2.

## Build and test

Install the Rust MSVC toolchain, Visual Studio C++ Build Tools and a Windows SDK. Run `Build.cmd` on x64 Windows to test and build the app. Install NSIS 3 to create the installer. See [Development.md](Development.md) for the browser tests and [Readme.txt](Readme.txt) for setup, power detection and troubleshooting.

The built-in scene adapts the supplied Unohana Minazuki ASCII web wallpaper. Microsoft WebView2 SDK files are distributed with the [license](dependencies/WebView2-LICENSE.txt) and [notices](dependencies/WebView2-NOTICE.txt). [Rust dependency licenses](dependencies/Rust-LICENSES.txt) ship with the installer.
