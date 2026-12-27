MINAZUKI 2.2.1   /   Windows 11 x64

INSTALL OR UPDATE
1. Extract the ZIP. Open Minazuki-Setup.exe and finish setup.
   Install over your existing copy to keep your settings and imported wallpapers.
   If v1.1 is stuck in the system tray, setup will ask it to exit.
2. Leave Open Minazuki checked. It puts the wallpaper behind the icons on
   your main display. Exit any other live wallpaper app using that screen.
3. Check Power sync > Laptop brand. Minazuki suggests a profile based
   on the manufacturer reported by Windows. Choose a different profile
   at any time. Watch Detected mode while switching power modes.

LAPTOP PROFILES
On compatible ASUS ROG / TUF and Lenovo Legion / LOQ models, Automatic
reads firmware and Windows settings. Try Armoury Crate or Fn + F5 on ASUS,
or Lenovo Vantage or Fn + Q on Lenovo. Acer, MSI, HP, Dell, Razer, Gigabyte
and Other use Windows power plans and power mode. Each profile remembers
your detection source, learned matches and middle-mode color. Wallpaper
assignments stay the same when you switch profiles.

ADD YOUR OWN LIVE WALLPAPER
1. Open Wallpapers > Add wallpaper. Select one or more files.
2. Select an item to preview it. Set the brightness, and for videos,
   playback speed (25% to 300%) and fit. Videos loop with audio muted.
3. Click Use for all modes, or pick different wallpapers for each
   power mode. Changes save automatically.
4. To give an imported wallpaper the original power-color effect, turn on
   the grayscale and red switch. Otherwise it keeps its own colors.
5. To restore the original scene, select Minazuki and Use for all modes.

COSMO MEDIA PLAYER PRO v1.02
Choose Add wallpaper, select the original DesktopHut ZIP and choose Use
for all modes. The wallpaper is a separate download. Approve the prompt
only for a trusted source. Edited project files may run in demo
mode. Look for Windows media under Mouse interaction.

Play a song in a player that appears in Windows media controls. Windows
media shows the track, cover and progress supplied by the player. The
equalizer uses the default playback device. Audio is processed locally.
The app never opens the microphone. Switch off Windows media to disable
this connection for the selected wallpaper.

Click the gear in the preview or on the desktop to adjust Cosmo. Scroll
inside its settings panel. Enable Online lyrics in Minazuki to send the
song title and artist to LRCLIB. Keep Karaoke lyrics enabled in Cosmo.
Lookup is off by default and some songs have no timed lyrics.

MOUSE INTERACTION
Select a wallpaper under Wallpapers. The built-in Minazuki scene always
ignores mouse input and changes with your power mode. Every import has a
Mouse interaction switch. It starts on, including for older imports.
Each choice is saved separately and applies to the preview and desktop.

Interactive web wallpapers can respond to movement, primary clicks,
scrolling and dragging. Try the preview, then use an empty area of the desktop. Windows
keeps its normal desktop gestures, including drag-to-select. Right-click
is reserved for Explorer. No keyboard input is sent to the desktop wallpaper.
Turning on mouse interaction cannot add controls to a picture or video.

To check the switch, add Source\examples\Mouse-Test.web as a wallpaper.
Try moving, clicking and dragging. The ring should follow your pointer.
Turn Mouse interaction off and repeat. The ring should stop responding.

SUPPORTED FILES
H.264 MP4 or M4V and WebM are suitable for looping video. Codec support
depends on your WebView2 and Windows installation. Animated GIF, WebP,
APNG, PNG, JPG and JPEG files are also accepted. Video speed applies only
to videos. Animated images keep their own timing.

For an offline web wallpaper, select a self-contained HTML file or a ZIP
with index.html and its assets. The .web extension is accepted for both
HTML and ZIP content. A ZIP may contain a nested project folder,
a project.json or LivelyInfo.json entry point, or a video wallpaper. Import
web projects from sources you trust. External sites, executable wallpapers
and proprietary scene packages are unsupported. Some web projects need
special wallpaper-engine APIs, internet access or unsupported assets and may
not render. Pausing is best effort for custom script timers and web projects.
Minazuki checks archives before writing files. An executable, a link, an
unsafe path or any unsupported project file blocks the whole ZIP. A media
project keeps only the selected video or image. Use a standard ZIP with
up to 4096 entries and 2 GiB of uncompressed data. Web projects have a
256 MiB limit and each UTF-8 text file has an 8 MiB limit.

Web wallpapers can run JavaScript. Choose No unless you trust the source.
The checks cannot prove all scripts are safe. Older web copies stay blocked.
Add a trusted original again to make a new copy with its own settings.

Minazuki stores local copies under %LOCALAPPDATA%\Minazuki\Wallpapers.
Make sure you have enough free space. Keep your original files elsewhere.
Remove deletes only the selected local copy. If its wallpaper was assigned
to a mode, that mode goes back to the built-in animation.

BUILT-IN MINAZUKI
The lowest mode fades to black and white. The highest starts the red
animation. For instance, ASUS Performance is the middle mode while Lenovo
Performance is the highest. Under Power sync, choose monochrome, red or
keep the last color for the middle mode. Minazuki only reads power settings.

REDUCE MEMORY USE
Close settings to release the preview while the wallpaper runs in the tray.
The built-in desktop uses Direct3D 11 when available. Check the active
renderer under Power sync > Desktop compatibility. Leave Use WebView2
for built-in wallpaper off for lowest memory use. Imports and the fallback
renderer use WebView2. Memory usage depends on the wallpaper and driver.

EDIT
Open Minazuki from the tray, the desktop shortcut or the Start menu.
Appearance follows the live wallpaper when you change power modes. Its
name appears above the controls. Adjust brightness, contrast, saturation,
hue, blur and zoom for any import. Compatible web projects also have their
own controls. Videos support speed and fit, and images support fit.
Each library entry keeps its own edits when you switch or restart.
Reset affects the appearance of this item only. Your mouse, media and
power settings stay in place.

For built-in Minazuki, use the Motion, ASCII and Effects controls.
Animation speed controls motion. Transition speed controls the change of
color. At 100%, red opens in 3.5 seconds and fades out in 2.5 seconds.
At 200%, each transition takes half as long. Double-click a slider to reset.
Original color accents brings back the subtle tint and red blade in the low mode.
The buttons under the preview affect only the preview. The desktop
always follows your detected mode. Limit FPS to 30 to reduce graphics use.

CLOSE OR REMOVE
Closing settings leaves the app in the tray. Start with Windows is on at
first install. It launches in the background when you sign in. If you turn
it off, the app remembers that choice. Right-click the tray icon to pause,
restart the wallpaper or exit and reveal your usual Windows background.
Use Windows Settings > Apps > Installed apps to uninstall Minazuki Live
Wallpaper. Uninstall removes shortcuts, startup entry, preferences and
imported copies. Your original files remain untouched.

IF THE MODE DOES NOT CHANGE
Open Power sync. Check Power plan, firmware (if available) and Windows
power mode. If a reading changes but the detected mode is wrong, select
Automatic. Switch to the lowest mode, wait for the readings to settle and
choose its Learn button. Repeat for the highest mode. Clear matches undoes
this. If all readings stay identical, choose a Manual mode under Detection.
If no mode is readable, the app keeps the last color, starting in monochrome.

IF THE WALLPAPER IS BLANK
Close any other live wallpaper app. Use the tray menu to restart the wallpaper.
If the preview moves but the desktop stays blank, open Power sync > Desktop
compatibility and try Use WebView2 for built-in wallpaper. If needed,
try the alternate desktop layer. The built-in preview and fallback need
WebGL 2. Settings and imports need Microsoft Edge WebView2 Runtime. For a missing runtime, use Microsoft's
Evergreen installer at https://developer.microsoft.com/microsoft-edge/webview2/
App log and preferences are in %LOCALAPPDATA%\Minazuki.

This is a personal, unsigned build. Windows may show an unknown publisher
warning. The optional Source folder includes the editable code and tests.
No other wallpaper software, account or web server is needed.
