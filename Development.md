# Minazuki 1.2 source

The Windows package includes a ready-to-run installer and a Source folder.

## Rebuild on Windows

Run Build.cmd from this directory on x64 Windows with .NET Framework 4.8 installed. It compiles the app into the payload directory, runs mode, mouse and import tests, and builds Minazuki-Setup.exe if NSIS 3 is installed in its usual location. Close any running copy of Minazuki from the tray before testing another build. The included EXE was cross-compiled against the .NET Framework 4.8 reference assemblies. A local rebuild can produce a different binary.

The dependencies directory contains the Microsoft.Web.WebView2 1.0.3351.48 SDK components for .NET Framework and x64, plus the license and notice. The installed Evergreen runtime provides the browser. The app loads the two pages from the local web folder using WebView2 virtual host mapping. It has no server or account.

## Files

- app/Library.cs imports copies under generated folder IDs, checks archive entries and resolves files within each wallpaper folder.
- app/MediaServer.cs answers local WebView2 resource requests and streams video byte ranges. The app does not listen on a network port.
- wallpaper/js/player.js handles muted playback, image pause frames, per-item fit and brightness, power colors, crossfades and fallback. Local HTML wallpapers run in a separate sandboxed frame. The host accepts control messages only from the built-in settings and desktop URLs.
- app/Model.cs contains profile selection, settings validation and persistence.
- app/Power.cs reads Windows power APIs and optionally the ASUS DSTS status through WMI. It never sets performance or fan modes.
- app/Desktop.cs places a child window behind the icons on the primary display. The alternate layer uses the WorkerW child on a raised desktop.
- app/DesktopMouse.cs monitors the primary mouse button and pointer only while an enabled import is ready on the desktop. It combines sampled positions with raw button edges to preserve quick clicks. It checks the window under the pointer and uses Explorer's accessibility hit test on button edges to exclude icons.
- app/MouseRoute.cs checks the active wallpaper, maps physical pixels to CSS coordinates and queues WebView2 mouse events in order. Movement is coalesced between button events. No clicks are sent to other OS windows.
- app/Controller.cs handles the tray, the sign-in switch and messages between the settings window and wallpaper.
- wallpaper/ contains the supplied Unohana Minazuki ASCII scene with the click trigger replaced by mode messages. The original portrait and font are preserved. The shader can render Silent in true grayscale.
- ui/ contains the settings page and live preview.
- Setup.nsi builds the per-user installer and uninstaller.
- tests/Profiles.cs covers both directions, plan names, GUIDs, firmware flags, overlays, learning, missing signals and preference storage.
- tests/interface.py and tests/renderer.py exercise the browser views with simulated Windows messages. Run them with Python, Playwright and a Chromium browser. Set CHROMIUM to the browser executable if needed. Tests do not require ASUS hardware.

## Mouse tests

Run these commands from the source directory after a Windows build. The browser tests use Python with Playwright installed. Set the CHROMIUM environment variable to your Chromium or Chrome executable.

```bat
tests\MouseTests.exe tests\mouse-packets.json
python tests\interaction.py tests\mouse-packets.json
```

The test sends the C# output through Chromium's Input.dispatchMouseEvent method at 150% scaling. It checks mouse and pointer events in a cross-origin sandboxed frame, the preview switch, pausing and switching wallpapers. The test uses local files and a simulated WebView2 host.

For a Windows desktop check, import examples/Mouse-Test.web, assign it to all modes, and move, click and drag over empty desktop space. Verify that clicking an icon or interacting with a foreground window does not increase the counter. Right-click should still open Explorer's menu. Switch interaction off and back on. Switch to the built-in wallpaper, then back to the test. Repeat after restarting Minazuki, including with the alternate desktop layer.

## Import testing

The Windows build runs LibraryTests.cs with generated fixtures. To also run the browser media tests, pass the built test executable a temporary output directory, followed by the paths to a short MP4, a WebM, a GIF, a WebP and the original supplied ASCII project ZIP, in that order. Run tests/media.py with the resulting catalog directory. The browser tests simulate the native message and resource transport. The original ZIP is a test input and is not required to install or run the app.

## Detection and limits

Automatic mode first looks for an exact learned match across the Windows plan, overlay and readable ASUS state. Next it checks for a recognized Silent or Turbo plan, then the ASUS mode, then Windows power mode. Other recognized balanced readings use the Performance preference. Missing readings keep the previous color. If none of the readings changes across modes, software cannot reliably distinguish them through these sources.

The firmware query runs separately so a blocked WMI provider cannot delay Windows plan updates. For unknown values, Power sync shows the other sources and lets you pick a specific one. Learn buttons store local matches only.

The Windows desktop layer and ASUS firmware are hardware and Windows build dependent. The remaining on-device checks are installing on Windows, switching with Fn + F5 on AC, signing out and back in, and removing the app through Installed apps. Explorer mouse hit testing, the Windows file picker and native WebView2 transport also need on-device verification. The app and installer are unsigned.

## Technical references

- [Windows raw mouse input](https://learn.microsoft.com/en-us/windows/win32/inputdev/using-raw-input)
- [Accessible list hit testing](https://learn.microsoft.com/en-us/windows/win32/api/oleacc/nf-oleacc-iaccessible-acchittest)
- [Chromium mouse dispatch](https://chromedevtools.github.io/devtools-protocol/tot/Input/#method-dispatchMouseEvent)
- [ASUS operating modes](https://www.asus.com/support/faq/1043747/)
- [Windows power plans](https://learn.microsoft.com/en-us/windows/win32/api/powersetting/nf-powersetting-powergetactivescheme)
- [Windows power mode identifiers](https://learn.microsoft.com/en-us/windows/win32/api/powrprof/nf-powrprof-powergetuserconfigureddcpowermode)
- [ASUS performance mode identifiers](https://github.com/seerge/g-helper/blob/main/app/AsusACPI.cs)
- [WebView2 runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)
- [Windows desktop composition notes](https://github.com/rocksdanister/lively/blob/core-separation/src/Lively/Lively/Core/WinDesktopCore.cs)
