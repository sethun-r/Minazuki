# Minazuki 1.1.1 source

The Windows package includes a ready-to-run installer and a Source folder.

## Rebuild on Windows

Run Build.cmd from this directory on x64 Windows with .NET Framework 4.8 installed. The first build downloads Roslyn 3.11.0, Microsoft Windows SDK contracts 10.0.19041.1 and .NET Framework 4.8 reference assemblies 1.0.3 from NuGet into .build, checking each SHA-256 before extraction. It compiles the app into the payload directory, runs mode, mouse, music and import tests, and builds Minazuki-Setup.exe if NSIS 3 is installed in its usual location. Close any running copy of Minazuki from the tray before testing another build. The included EXE was cross-compiled against the .NET Framework 4.8 reference assemblies. A local rebuild can produce a different binary.

The dependencies directory contains the Microsoft.Web.WebView2 1.0.3351.48 SDK components for .NET Framework and x64, plus the license and notice. NAudio.Core and NAudio.Wasapi 2.2.1 are included under the MIT license. The installed Evergreen runtime provides the browser. The app loads the two pages from the local web folder using WebView2 virtual host mapping. It has no server or account.

## Startup checks

The release build must use the .NET Framework 4.8 reference assemblies by explicit path. A search path alone can select incompatible string methods from the compiler host. Power detection now backs off after an unexpected provider failure so the settings window can still open.

The Windows workflow runs tests/Startup.ps1 before rebuilding. This tests the installer in the repository, including its embedded executable. The test is restricted to a clean GitHub-hosted Windows runner.

## Files

- app/Library.cs imports copies under generated folder IDs, checks archive entries and resolves files within each wallpaper folder.
- app/MediaServer.cs answers local WebView2 resource requests and streams video byte ranges. The app does not listen on a network port.
- wallpaper/js/player.js handles muted playback, image pause frames, per-item fit and brightness, power colors, crossfades and fallback. Local HTML wallpapers run in a separate sandboxed frame. The host accepts control messages only from the built-in settings and desktop URLs.
- app/WindowsPlayback.cs reads the current Windows media session on a worker. The title, artist, album, scaled cover and timeline stay in memory.
- app/Spectrum.cs reads the default render endpoint using WASAPI loopback and computes 64 frequency bands per channel with a 2048-sample Hann window.
- app/MusicFeed.cs shares one feed between the live desktop and preview. When both targets are inactive it releases the capture and clears the current song. Online lyrics require a separate preference. The host accepts only the current song, uses a fixed HTTPS endpoint and disallows redirects.
- wallpaper/js/web-pause.js installs the DesktopHut callbacks inside recognized Cosmo frames at document creation. The host verifies eight SHA-256 file digests on import and startup. Other imports have no music feed.
- app/Model.cs contains profile selection, settings validation and persistence.
- app/Power.cs reads Windows power APIs and optionally the ASUS DSTS status through WMI. It never sets performance or fan modes.
- app/Desktop.cs places a child window behind the icons on the primary display. The alternate layer uses the WorkerW child on a raised desktop.
- app/DesktopMouse.cs monitors the primary mouse button, wheel and pointer only while an enabled import is ready on the desktop. It combines sampled positions with raw button edges to preserve quick clicks. It checks the window under the pointer and uses Explorer's accessibility hit test on button edges to exclude icons.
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

## Cosmo checks

The browser integration test takes the original Cosmo Media Player Pro v1.02 ZIP as a local fixture. The wallpaper is not redistributed. After Build.cmd, run these commands from the source directory. Substitute the actual ZIP path.

~~~bat
.build\csc\tools\csc.exe /nologo /target:exe /platform:x64 /out:payload\LibraryTests.exe /r:payload\Minazuki.exe /r:System.Web.Extensions.dll /r:System.IO.Compression.dll tests\LibraryTests.cs
payload\LibraryTests.exe "%TEMP%\MinazukiCosmo" "C:\Downloads\Cosmo.zip"
python tests\cosmo.py "%TEMP%\MinazukiCosmo"
del payload\LibraryTests.exe
~~~

The test uses simulated media messages and local lyric responses. It checks the real page, cover art, timeline, audio callbacks, scrolling, preference synchronization and privacy controls. MusicTests.cs separately verifies the FFT with generated signals. On Windows, play a track visible in system media controls, pause, seek and switch tracks. Check that the sound meter follows the default output device and that switching off Windows media clears the player. A live device and a player that publishes metadata are required for these final checks.

## Detection and limits

Automatic mode first looks for an exact learned match across the Windows plan, overlay and readable ASUS state. Next it checks for a recognized Silent or Turbo plan, then the ASUS mode, then Windows power mode. Other recognized balanced readings use the Performance preference. Missing readings keep the previous color. If none of the readings changes across modes, software cannot reliably distinguish them through these sources.

The firmware query runs separately so a blocked WMI provider cannot delay Windows plan updates. For unknown values, Power sync shows the other sources and lets you pick a specific one. Learn buttons store local matches only.

The Windows desktop layer and ASUS firmware are hardware and Windows build dependent. The remaining on-device checks include switching with Fn + F5 on AC, signing out and back in, and removing the app through Installed apps. Explorer mouse hit testing, the Windows file picker and native WebView2 transport also need on-device verification. The app and installer are unsigned.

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
