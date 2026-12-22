//! The media session and loopback workers run only for active music targets.
//! Native handles stay on their originating thread. A slow player cannot stall audio.
use base64::{engine::general_purpose::STANDARD, Engine};
use minazuki::audio::{Spectrum, Timeline, Track};
use std::{
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    core::Result,
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{DataReader, IRandomAccessStreamReference},
    Win32::{
        Foundation::E_FAIL,
        Media::Audio::*,
        System::{Com::*, WinRT::*},
    },
};

fn cover(image: IRandomAccessStreamReference) -> Result<String> {
    let stream = image.OpenReadAsync()?.get()?;
    let n = stream.Size()?;
    if n == 0 || n > 8 * 1024 * 1024 {
        return Err(E_FAIL.into());
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let mut bytes = vec![0; reader.LoadAsync(n as u32)?.get()? as usize];
    reader.ReadBytes(&mut bytes)?;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"\xff\xd8") {
        "jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return Err(E_FAIL.into());
    };
    Ok(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}
type Playback = Option<(Arc<Track>, Timeline)>;
fn playback(
    manager: &Manager,
    previous: Option<&Arc<Track>>,
    retry: &mut Instant,
) -> Result<(Arc<Track>, Timeline)> {
    let session = manager.GetCurrentSession()?;
    let props = session.TryGetMediaPropertiesAsync()?.get()?;
    let title = props.Title()?.to_string().trim().to_owned();
    if title.is_empty() {
        return Err(E_FAIL.into());
    }
    let artist = props
        .Artist()
        .unwrap_or_default()
        .to_string()
        .trim()
        .to_owned();
    let album_title = props
        .AlbumTitle()
        .unwrap_or_default()
        .to_string()
        .trim()
        .to_owned();
    let player = session.GetPlaybackInfo()?;
    let playing = player.PlaybackStatus()? == Status::Playing;
    let rate = player.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.);
    let mut time = Timeline::from_clock(0., 0., 0., 1., playing);
    if let Ok(t) = session.GetTimelineProperties() {
        let start = t.StartTime().unwrap_or_default().Duration as f64;
        let length = (t.EndTime().unwrap_or_default().Duration as f64 - start) / 1e7;
        let pos = (t.Position().unwrap_or_default().Duration as f64 - start) / 1e7;
        let stamp =
            t.LastUpdatedTime().unwrap_or_default().UniversalTime as f64 / 1e7 - 11644473600.;
        let age = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
            - stamp;
        time = Timeline::from_clock(pos, length, age, rate, playing)
    }
    let old =
        previous.filter(|t| t.title == title && t.artist == artist && t.album_title == album_title);
    let retry_cover = old.is_none_or(|t| t.thumbnail.is_empty() && Instant::now() >= *retry);
    if let Some(t) = old.filter(|t| !retry_cover && t.status == time.status) {
        return Ok((t.clone(), time));
    }
    let thumbnail = if retry_cover {
        *retry = Instant::now() + Duration::from_secs(8);
        props.Thumbnail().and_then(cover).unwrap_or_default()
    } else {
        old.map(|t| t.thumbnail.clone()).unwrap_or_default()
    };
    Ok((
        Arc::new(Track {
            title,
            artist,
            album_title,
            thumbnail,
            status: time.status.clone(),
        }),
        time,
    ))
}
fn sessions(stop: Arc<AtomicBool>, tx: SyncSender<Playback>) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return;
    }
    let mut manager = None;
    let mut last = None;
    let mut retry = Instant::now();
    while !stop.load(Ordering::Acquire) {
        if manager.is_none() {
            manager = Manager::RequestAsync().and_then(|op| op.get()).ok()
        }
        let reading = manager
            .as_ref()
            .and_then(|m| playback(m, last.as_ref(), &mut retry).ok());
        last = reading.as_ref().map(|(t, _)| t.clone());
        if tx.send(reading).is_err() {
            break;
        }
        if last.is_none() {
            manager = None
        }
        thread::sleep(Duration::from_millis(800));
    }
    drop(manager);
    unsafe { RoUninitialize() }
}

#[derive(Clone, Copy)]
enum Encoding {
    Float,
    Pcm16,
    Pcm24,
    Pcm32,
}
impl Encoding {
    fn decode(self, b: &[u8]) -> f32 {
        match self {
            Self::Float => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Self::Pcm16 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.,
            Self::Pcm24 => i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2147483648.,
            Self::Pcm32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.,
        }
    }
}
struct Meter {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    encoding: Encoding,
    stride: usize,
    right: usize,
    id: String,
    fft: Spectrum,
    last: Instant,
}
unsafe fn output() -> Result<(IMMDevice, String)> {
    let devices: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
    let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
    let id = webview2_com::take_pwstr(device.GetId()?);
    Ok((device, id))
}
impl Meter {
    unsafe fn start(device: IMMDevice, id: String) -> Result<Self> {
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let ptr = client.GetMixFormat()?;
        if ptr.is_null() {
            return Err(E_FAIL.into());
        }
        let fmt = ptr.read_unaligned();
        let tag = if fmt.wFormatTag == 0xfffe && fmt.cbSize >= 22 {
            ptr.cast::<WAVEFORMATEXTENSIBLE>()
                .read_unaligned()
                .SubFormat
                .data1
        } else {
            fmt.wFormatTag as u32
        };
        let init = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            1_000_000,
            0,
            ptr,
            None,
        );
        CoTaskMemFree(Some(ptr.cast()));
        init?;
        let encoding = match (tag, fmt.wBitsPerSample) {
            (3, 32) => Encoding::Float,
            (1, 16) => Encoding::Pcm16,
            (1, 24) => Encoding::Pcm24,
            (1, 32) => Encoding::Pcm32,
            _ => return Err(E_FAIL.into()),
        };
        let stride = fmt.nBlockAlign as usize;
        let step = (fmt.wBitsPerSample / 8) as usize;
        let right = if fmt.nChannels > 1 { step } else { 0 };
        if stride < right + step || fmt.nSamplesPerSec == 0 {
            return Err(E_FAIL.into());
        }
        let fft = Spectrum::new(fmt.nSamplesPerSec);
        let capture = client.GetService()?;
        client.Start()?;
        Ok(Self {
            client,
            capture,
            encoding,
            stride,
            right,
            id,
            fft,
            last: Instant::now(),
        })
    }
    unsafe fn read(&mut self) -> Result<Option<Vec<u16>>> {
        let mut received = false;
        while self.capture.GetNextPacketSize()? > 0 {
            let mut data = null_mut();
            let mut count = 0;
            let mut flags = 0;
            self.capture
                .GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
            if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                for _ in 0..count {
                    self.fft.push(0., 0.)
                }
            } else {
                let bytes =
                    std::slice::from_raw_parts(data.cast_const(), count as usize * self.stride);
                for frame in bytes.chunks_exact(self.stride) {
                    self.fft.push(
                        self.encoding.decode(frame),
                        self.encoding.decode(&frame[self.right..]),
                    )
                }
            }
            self.capture.ReleaseBuffer(count)?;
            received = true;
        }
        if received {
            self.last = Instant::now()
        }
        if !received && self.last.elapsed() > Duration::from_millis(120) {
            return Ok(None);
        }
        Ok(Some(self.fft.read()))
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
fn audio(stop: Arc<AtomicBool>, tx: SyncSender<Vec<u16>>) {
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let mut meter: Option<Meter> = None;
        let mut retry = Instant::now();
        let mut sent = false;
        while !stop.load(Ordering::Acquire) {
            if Instant::now() >= retry {
                retry = Instant::now() + Duration::from_secs(4);
                match output() {
                    Ok((device, id)) => {
                        if meter.as_ref().is_none_or(|m| m.id != id) {
                            meter = Meter::start(device, id).ok()
                        }
                    }
                    Err(_) => meter = None,
                }
            }
            let levels = match meter.as_mut().map(|m| m.read()) {
                Some(Ok(v)) => v,
                Some(Err(_)) => {
                    meter = None;
                    None
                }
                None => None,
            };
            match levels {
                Some(v) if v.iter().any(|x| *x != 0) => {
                    if tx.try_send(v).is_ok() {
                        sent = true
                    }
                }
                _ if sent => {
                    if tx.try_send(vec![0; 128]).is_ok() {
                        sent = false
                    }
                }
                _ => (),
            }
            thread::sleep(Duration::from_millis(32));
        }
        drop(meter);
        CoUninitialize()
    }
}
pub struct Feed {
    stop: Arc<AtomicBool>,
    pub playback: Receiver<Playback>,
    pub levels: Receiver<Vec<u16>>,
    pub track: Option<Arc<Track>>,
    pub resend: bool,
}
impl Feed {
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, playback) = mpsc::sync_channel(1);
        let flag = stop.clone();
        thread::spawn(move || sessions(flag, tx));
        let (tx, levels) = mpsc::sync_channel(1);
        let flag = stop.clone();
        thread::spawn(move || audio(flag, tx));
        Self {
            stop,
            playback,
            levels,
            track: None,
            resend: true,
        }
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_formats() {
        assert_eq!(Encoding::Pcm16.decode(&[0, 128]), -1.);
        assert_eq!(Encoding::Pcm24.decode(&[0, 0, 64]), 0.5);
        assert_eq!(Encoding::Pcm32.decode(&[0, 0, 0, 64]), 0.5);
        assert_eq!(Encoding::Float.decode(&0.3f32.to_le_bytes()), 0.3);
    }
}
