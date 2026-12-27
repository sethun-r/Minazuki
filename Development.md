# Minazuki 2.2.1 development

## Build and test on macOS

Install Rust and Xcode command-line tools on macOS 13 or later. Use the stable Rust toolchain.

~~~sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked
bash macos/build.sh
target/mac/Minazuki.app/Contents/MacOS/Minazuki --self-test
open target/mac/Minazuki.app
~~~

The universal app uses the Rust controller in `src/mac.rs` and a thin Objective-C bridge to AppKit and WebKit. The Mac controller has a single selection and remembers its own click and color preferences. The Mac settings page never loads Windows power controls. `macos/Assets.h` serves bundled pages and per-import resources using a private URL scheme with bounded reads. Only messages from the trusted top-level settings page can change preferences. Imports use the same Rust validation as on Windows.

The desktop window sits below the Finder icon layer on the primary display and ignores mouse input. An AppKit monitor observes primary clicks, checks the window layer and passes eligible gestures to the controller. It does not capture keystrokes or request Accessibility. If the app already has that access it can also reject individual Finder items. Dragging, a long press, pausing and selecting an import suppress color changes. Moving the mouse is observed only for interactive web imports.

The Mac bundle prepends `macos/canvas.js` to the shared renderer. WebKit uses WebGL 2 by default. If WebGL initialization fails, Canvas 2D animates the same portrait and glyphs with simplified effects, capped at 30 fps on the desktop and 20 fps in the preview.

Run `python tests/mac_interface.py` with Chromium and Playwright to test settings and simulate a failed graphics context. The native smoke test uses an isolated temporary library and a nonpersistent web data store. It sends test clicks through the controller, reads the rendered pixels, checks a local .web import and reopens settings. It never injects clicks into another app. For a physical check, press and release on an empty desktop area, then test drag selection, a foreground window and the menu bar color switch. Test the click setting after quitting and relaunching.

The Mac workflow combines both CPU architectures, ad-hoc signs the bundle and tests it on Apple Silicon and Intel before publishing the ZIP. The release workflow verifies successful Windows and Mac runs for the same commit, publishes their original artifacts together and compares the downloads byte for byte.

## Build the Windows application

Use x64 Windows, the stable Rust MSVC toolchain, Visual Studio C++ Build Tools, the Windows 10 or 11 SDK (including rc.exe and fxc.exe) and the Evergreen WebView2 Runtime. NSIS 3 is required to build the installer.

~~~bat
rustup target add x86_64-pc-windows-msvc
Build.cmd
~~~

The build runs the Rust tests and compiles the native application using Cargo.lock. It copies the application, web files and notices into **target\payload**. Run **target\payload\Minazuki.exe** to try it. Exit any running instance from the tray first. With NSIS installed, the build also creates **Minazuki-Setup.exe** in the project root. The installer is a release asset. It is excluded from version control.

## Per-wallpaper appearance

The built-in scene uses its own slider map. Each imported Paper stores its own adjustments and validated web property overrides. On import and reload, src/properties.rs reads a bounded local project manifest. The UI shows the live item's metadata using text nodes. It supports numeric sliders, boolean switches, color pickers and dropdowns. It skips external files, unsupported types and layout markup. The app never executes manifest expressions.

Both settings pages load ui/appearance.js. The controls follow the live ID, independently of the previous library selection. The shared player applies filters without recreating the media element. The web bridge forwards changed project properties only to the wallpaper's frame. The app does not import arbitrary preferences from an embedded web page.

## Architecture

- **src/host/mod.rs** owns the application state on a single UI thread. A normal launch opens settings independently of Explorer attachment. The **--startup** switch starts in the tray. The **--exit** switch signals a running instance and waits for shutdown.
- **src/host/platform.rs** handles the Win32 message loop callbacks, file picker, single-instance signals, startup registration and tray commands. Window messages are queued so that reentrant callbacks cannot borrow the controller twice.
- **src/host/desktop.rs** places a child window behind the desktop icon view on the primary display. Compatibility mode uses the alternate WorkerW surface where available. The mouse handler checks the foreground surface and excludes desktop icons at button edges. It registers raw mouse input only when an interactive import has loaded.
- **src/mouse.rs** maps physical screen coordinates to CSS pixels. It preserves the ordering of button edges and coalesces queued motion. WebView2 dispatches the resulting events inside the page.
- **src/brand.rs** defines manufacturer matching, mode names, plan aliases and allowed sources. **src/model.rs** migrates old settings, restores per-brand preferences and selects colors and wallpaper slots. **src/host/power.rs** reads power plans and overlays. Only the selected ASUS or Lenovo profile starts a firmware reader. A worker calls ASUS DSTS or Lenovo GetSmartFanMode through WMI. Neither method changes power settings.
- **src/host/native.rs** draws the built-in scene in Direct3D 11. The small fluid and cell textures feed a full-resolution glyph pass. A one-shot timer paces presentation while allowing window messages through. On driver failure the host switches to WebView2. Closing the last browser surface releases its environment.
- **build.rs** combines **app/scene.hlsl** with the existing GLSL passes and builds shader bytecode with the Windows SDK. The glyphs come from **wallpaper/fonts/atlas.js**. If the portrait changes, run **python tests/texture.py** with Playwright and Chromium to refresh **app/figure.rg.z**. The file stores two channels for brightness and coverage.
- **src/catalog.rs** imports copies into randomly named folders and validates paths, ZIP limits, file types and metadata. **src/host/web.rs** maps the trusted web pages and handles per-import origins. **src/host/stream.rs** serves bounded video ranges through a read-only COM stream. No local listening socket is required.
- **src/host/media.rs** uses Windows media sessions for song information and WASAPI render loopback for audio. **src/audio.rs** produces 64 FFT magnitudes per channel. The app stops its workers when no recognized Cosmo view is active. **src/host/lyrics.rs** restricts optional queries to LRCLIB using the current song. Lyrics are disabled by default.
- **ui/** contains the controls and preview. **wallpaper/** contains the supplied ASCII scene and WebGL renderer. **wallpaper/js/player.js** swaps imported layers, handles playback and applies mouse settings. **wallpaper/js/web-pause.js** installs pause handling and the Cosmo callbacks. The Rust host verifies eight Cosmo assets on import and reload.
- **Setup.nsi** upgrades per-user installations in place. The application uses the existing LocalAppData\Minazuki settings, Wallpapers and WebView2 folders. Uninstalling removes these folders.

## Automated checks

Run **cargo test --locked** for portable tests of power mode selection, v1 settings, media timing, FFT, mouse routing, range parsing, imports and isolation. Windows builds additionally exercise the native COM stream and loopback sample formats.

The Windows workflow installs the checksum-verified v2.2.0 installer from GitHub Releases on a clean hosted runner, opens settings, seeds a wallpaper library and upgrades the running application. It verifies that the installed app matches the build and that normal launch and a second launch after tray startup both reach a responsive settings page. It checks graceful shutdown and compares the settings and wallpaper hashes. The installer test is restricted to an isolated GitHub-hosted Windows runner.

An additional Windows integration test opens the real wallpaper page in a WebView2 window with an isolated data folder. It imports a local .web file, verifies the contents of a byte-range response and dispatches a drag and click through the native Rust route. It does not replace the desktop. Run it on a Windows desktop with WebView2 installed.

~~~bat
cargo test --locked --release --target x86_64-pc-windows-msvc --bin Minazuki webview_import_and_input -- --ignored --nocapture
~~~

### Built-in renderer and RAM

Run the following after building on Windows with PowerShell 7. The test uses a temporary 1920 × 1080 window in place of Explorer. It starts fresh processes for Direct3D 11 (WARP software rendering on CI) and WebView2 with the same monochrome built-in scene and default appearance settings. Each run opens the settings preview and closes it before sampling memory. It checks the browser process count and reports the median private working set of the test process and descendants after warm-up. This comparison excludes GPU memory. It measures the renderer fixture, so expect different numbers on a physical laptop. The Direct3D test also reads back pixels to check monochrome, red, transitions, reversal, accents, resizing the character grid and pause.

~~~bat
pwsh -File tests\Memory.ps1
~~~

## Browser integration

Install Python, Playwright and Chromium. Set CHROMIUM to a Chromium executable if needed. Run the following from the project root. Use only reviewed local fixtures. The example requires --trusted-fixtures to consent to web content. The Cosmo ZIP and original ASCII ZIP are separate test inputs.

~~~bat
cargo run --locked --example fixtures -- --trusted-fixtures target\mouse
python tests\interaction.py target\mouse\packets.json
python tests\interface.py
python tests\renderer.py

cargo run --locked --example fixtures -- --trusted-fixtures target\media sample.mp4 sample.webm sample.gif sample.webp ASCII.zip
python tests\media.py target\media

cargo run --locked --example fixtures -- --trusted-fixtures target\cosmo Cosmo.zip
python tests\cosmo.py target\cosmo
~~~

The browser tests use local files, simulated WebView2 messages and simulated lyrics and media data. The mouse test sends the Rust event packets through Chromium at 150% scaling. For a physical desktop check, import **examples\Mouse-Test.web** and use the pointer on empty desktop space. Confirm movement, clicks, scrolling, dragging and the per-item switch. Check that desktop icons and foreground applications remain usable.

Check Fn + F5 on ASUS and Fn + Q on Lenovo models with supported firmware. Compare each detected mode and color with the vendor app. On other profiles compare plan and Windows power mode changes. Switch brands twice and confirm the original source and learned matches return. With Cosmo, play a song exposed by Windows media controls, then pause, seek, switch tracks and change the default output device. Verify that disabling Windows media clears the player. These device checks require a real desktop and playback source.

## Import security

The native picker passes a local file to src/catalog/import.rs. It checks ZIP directory bounds and consistency before processing entries, validates names, types, sizes, checksums and media headers, and uses a bounded read for each file. Finder metadata is discarded and README.md is never installed. A media project publishes only the selected file under a generated name.

For a web project, the first pass returns a SHA-256 digest covering the entry point and a sorted map from logical asset names to content hashes. Only native code can submit the digest again after consent. Minazuki checks the source again, writes data under generated names in a staging folder, verifies the copied bytes and renames the folder. It never sends project paths to the shell.

On load, the app verifies the saved index and the assets against the approved digest. Both native servers resolve only registered virtual names. Old web folders without approval stay blocked. The digest detects accidental changes and binds consent to content. It cannot authenticate a publisher or protect against an attacker who controls the local account and its preferences.

The portable tests use inert fixtures to cover rejected ZIPs, cancellation, byte changes, upgrade behavior and resource isolation. The native smoke tests also check that review creates no wallpaper files.
