# Minazuki v2.2.1

Minazuki is a live wallpaper app for Windows and macOS. On Mac, click the desktop to change the built-in animation. On Windows, the wallpaper follows your laptop’s power mode.

## Security update for wallpaper imports

**Upgrading from v2.2.0 or earlier?** Your previous web wallpapers stay in the library as **Web · blocked**. They cannot load in the preview or on the desktop. Use **Add wallpaper** to select a trusted original again. The new copy has its own settings. Existing images, videos and the built-in wallpaper need no approval.

- Minazuki checks ZIP and zipped .web files before writing wallpaper files. An unsupported file such as a program, shell script, shortcut or nested archive blocks the whole import. Unsafe paths, links, encrypted files, duplicate names and oversized archives are also rejected.
- For an image or video project, Minazuki copies only the selected media. A web project can run JavaScript. If you do not know who made it, **cancel the native prompt**. Cancelling leaves no imported files. Only approve projects from sources you trust.
- Approved web content is stored as data and opened in a restricted browser frame. Minazuki checks its contents on restart. Changed or missing files can block playback. These checks cannot establish that every script is harmless.
- Use a single standard ZIP, stored or deflated, with up to 4,096 entries and 2 GiB of uncompressed data. Web projects are limited to 256 MiB and individual UTF-8 text assets to 8 MiB. Highly compressed files, split archives, ZIP64 and arbitrary binary blobs are unsupported.

## Edit the wallpaper on your desktop

1. Apply a wallpaper under **Wallpapers**. Opening **Appearance** always returns to the wallpaper on your desktop, even if you were previewing a different one.
2. Check the name above the controls. Edit a value to see it change on the desktop and in the preview. On Windows the editor follows power mode changes while it stays open.
3. Switch away and come back to pick up where you left off. Changes save automatically on this computer, separately for each library entry. **Reset** restores only the displayed wallpaper's appearance and leaves your input and media preferences in place.

| Live wallpaper | Appearance controls |
| --- | --- |
| Built-in Minazuki | Motion, transition speed, frame limit, ASCII density, size, effects and original color accents |
| All imports | Brightness, contrast, saturation, hue, blur and zoom |
| Image or video | Screen fit, plus speed for videos |
| Web project | Mouse interaction and supported project sliders, switches, colors and lists under **Wallpaper controls** |

Compatible web projects expose controls through `project.json` or `LivelyProperties.json` and implement the corresponding listener. A plain HTML page still gets Minazuki's visual adjustments. Settings inside a wallpaper's own gear menu can use separate storage. The original files stay untouched.

## Install on Mac

1. Download [Minazuki-macOS-Universal.zip](https://github.com/sethun-r/Minazuki/releases/download/v2.2.1/Minazuki-macOS-Universal.zip). The same app supports Apple Silicon and Intel Macs running macOS 13 or later.
2. Quit any existing copy. Unzip the file, move **Minazuki.app** into **Applications** and open it. This build is ad-hoc signed and has no Apple notarization. If macOS blocks it, review [Apple’s app safety guidance](https://support.apple.com/en-us/102445) before deciding whether to open it.
3. With the built-in wallpaper active, **left-click an empty spot on your main desktop**. Minazuki turns red. Click again to return to monochrome. A single trackpad click works too.
4. Close settings to leave Minazuki running. Use the half-circle menu bar icon to reopen settings, switch colors, pause or quit.

The Mac app has one active wallpaper. It remembers your last color and the **Click desktop to switch color** setting. You can also click the preview or use the color button. Adjust speed, density, brightness, frame limit and other effects in **Appearance**. **Open at login** is optional.

Use **Add wallpaper** to import a local web project, image or video. The app keeps a copy under `~/Library/Application Support/Minazuki/Wallpapers`. Choose an item and click **Set wallpaper** to use it again. Web imports have their own **Mouse interaction** switch. They run in WebKit and may depend on browser features or codecs. The Windows media bridge for Cosmo and laptop power profiles are Windows-only.

Finder keeps the original click. macOS may also reveal your desktop, depending on your system settings. On desktops where Finder icons share the desktop window, a click on an icon can also switch color. To avoid this, turn off desktop click switching and use the menu bar or preview instead.

## Install or upgrade on Windows

On Windows 11 x64, give each mode a different wallpaper or use one scene that changes color. Minazuki reads your power settings without changing power plans, fan speeds or performance limits.

1. Download [Minazuki-Setup.exe](https://github.com/sethun-r/Minazuki/releases/download/v2.2.1/Minazuki-Setup.exe) or run the installer in the Windows package. The installer is unsigned.
2. Install v2.2.1 directly over the previous version to keep your settings and wallpaper library. If v1.1 shows only a tray icon, the installer can close that copy. Uninstalling first removes imported copies.
3. In **Power sync → Laptop brand**, check the suggested brand or select your own. Start with **Detection → Automatic**.
4. Open **Wallpapers → Add wallpaper**. Select an import, then choose **Use for all modes** or assign it to individual modes.
5. Close settings to leave the wallpaper running. The tray menu includes pause, restart and exit.

The wallpaper uses the primary display. Settings and imports require [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). The built-in preview and compatibility renderer need WebGL 2.

## Windows laptop profiles and color changes

Minazuki suggests a brand from Windows when you first open it. Changing the profile updates the mode names, detection options and wallpaper menus immediately. Each profile remembers its detection source, learned matches and middle-mode color. Wallpaper assignments and appearance controls are shared.

| Profile | Monochrome | Configurable | Red |
| --- | --- | --- | --- |
| ASUS ROG / TUF | Silent | Performance | Turbo |
| Lenovo Legion / LOQ | Quiet | Balance | Performance |
| Acer Predator / Nitro | Quiet | Balanced | Turbo |
| MSI | Silent | Balanced | Extreme Performance |
| HP OMEN / Victus | Eco | Balanced | Performance |
| Dell Alienware / G | Quiet | Balanced | Performance |
| Razer Blade | Silent | Balanced | Boost |
| Gigabyte AORUS | Quiet | Normal | Performance |
| Other | Efficiency | Balanced | Best performance |

On compatible Lenovo and ASUS laptops, **Automatic** checks firmware as well as Windows power settings. Try Fn + Q on Lenovo or Fn + F5 on ASUS and watch **Detected mode**. The other profiles use Windows power plans and power mode. The profile labels represent the three wallpaper slots. Your laptop may use different names or offer additional modes.

If the readings change but the wrong color appears, use **Learn your modes**. Save one match at each end of the range. If Windows reports the same readings for both, choose a **Manual** mode under **Detection**. For imports, enable the grayscale and red option on the selected wallpaper to apply the effect.

## Reducing memory use on Windows

The Rust host renders the built-in scene with Direct3D 11 on supported drivers. **Close the settings window** to release the WebView2 preview while the wallpaper continues in the tray. Under **Power sync → Desktop compatibility**, check which renderer is active. Leave **Use WebView2 for built-in wallpaper** off for lower memory use. If Direct3D fails, the app falls back to WebView2 automatically. The switch also lets you force WebView2 if the desktop looks blank.

Web, image and video imports still use WebView2. They can start without loading the built-in scene's graphics resources. To reduce graphics work, lower **Appearance → Frame limit** or enable **Pause during full-screen apps**.

## Cosmo Media Player Pro v1.02 on Windows

1. Open Minazuki v2.2.1.
2. Choose **Wallpapers → Add wallpaper**, select the original [Cosmo Media Player Pro v1.02 ZIP](https://www.desktophut.com/cosmo-media-player-pro-v102-live-wallpaper-0ezf) and select **Use for all modes**. The wallpaper is a separate download. Approve the web prompt only if you trust the source. Add the original ZIP again if your previous copy is blocked.
3. Play music in an app that appears in Windows media controls. **Windows media** is on by default for this package. The wallpaper shows song details, album art and playback progress when the player provides them. The equalizer reacts to audio on the default Windows playback device. Use your music app to control playback.
4. Click the gear in the wallpaper to customize its appearance. The preview and desktop share these settings. Keep **Mouse interaction** on to use the gear.
5. For synchronized lyrics, enable **Online lyrics** in Minazuki and keep karaoke lyrics on in Cosmo. Online lookup sends the song title and artist to LRCLIB. It starts off. A timed match may be unavailable for some songs.

The media connection is limited to the recognized v1.02 files. A renamed or nested ZIP works. A modified script or a different wallpaper version may open as a regular web wallpaper. Turn **Windows media** off to stop sharing playback with this import. Minazuki processes output levels locally, never uses the microphone and saves no audio.

## Windows mouse interaction

Select an imported wallpaper under **Wallpapers** to see **Mouse interaction**. Each import has its own switch, enabled by default, including older imports. Turning it off takes effect immediately in the preview and on the desktop. The built-in Minazuki scene always ignores the mouse and follows your power mode.

- Interactive web wallpapers can respond to movement, primary clicks, wheel scrolling and drags on empty desktop space. Windows still handles its normal icon selection and desktop gestures.
- Right-click remains available to Explorer. The desktop wallpaper receives no keyboard input.
- Images and videos play normally. The switch does not add actions to files that have none.

To check input, import [Mouse-Test.web](examples/Mouse-Test.web) and try the preview. Apply it, then move the mouse over empty desktop space, click and drag. A ring follows the pointer and the counter updates. Turn the switch off and try again.

## Import formats

Use a self-contained HTML file or ZIP with the web page and its local assets. A `.web` file can contain either format. Web wallpapers run in isolated frames with no direct network access. Cosmo’s optional lyrics lookup runs through Minazuki. Projects that depend on online resources, proprietary engine APIs or executable plugins may need changes.

The app also supports MP4, M4V, WebM, GIF, WebP, PNG, APNG and JPEG. Codec availability depends on the platform and its web engine.

## Build and test

On Mac, install Rust and Xcode command-line tools. Run `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and `bash macos/build.sh` to create `target/mac/Minazuki.app`. See [Development.md](Development.md) for the Mac tests.

On Windows, install the Rust MSVC toolchain, Visual Studio C++ Build Tools and a Windows SDK. Run `Build.cmd` on x64 Windows to test and build the app. Install NSIS 3 to create the installer. See [Development.md](Development.md) for the browser tests and [Readme.txt](Readme.txt) for setup, power detection and troubleshooting.

The built-in scene adapts the supplied Unohana Minazuki ASCII web wallpaper. Microsoft WebView2 SDK files are distributed with the [license](dependencies/WebView2-LICENSE.txt) and [notices](dependencies/WebView2-NOTICE.txt). [Rust dependency licenses](dependencies/Rust-LICENSES.txt) ship with the installer.
