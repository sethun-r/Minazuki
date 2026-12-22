//! Read-only power providers. A stalled WMI query never blocks the window.
use minazuki::model::{Mode, Reading};
use std::{
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows::{
    core::{w, BSTR},
    Win32::System::{Com::*, Rpc::*, Variant::VARIANT, Wmi::*},
};
use windows_sys::{
    core::GUID,
    Win32::{Foundation::LocalFree, System::Power::*},
};

// Some Windows SDKs omit the overlay entry point from PowrProf.lib.
// PowerGetActiveScheme already imports this system DLL for the process lifetime.
fn overlay() -> Option<String> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type ReadOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
    unsafe {
        let module = GetModuleHandleW(windows_sys::core::w!("powrprof.dll"));
        if module.is_null() {
            return None;
        }
        let address = GetProcAddress(module, c"PowerGetActualOverlayScheme".as_ptr().cast())?;
        let read: ReadOverlay = std::mem::transmute(address);
        let mut id = std::mem::zeroed();
        (read(&mut id) == 0).then(|| guid(id))
    }
}
fn guid(g: GUID) -> String {
    uuid::Uuid::from_fields(g.data1, g.data2, g.data3, &g.data4).to_string()
}

pub fn poll(r: &mut Reading) {
    unsafe {
        let mut scheme = null_mut();
        r.plan.clear();
        r.plan_id.clear();
        r.overlay.clear();
        if PowerGetActiveScheme(null_mut(), &mut scheme) == 0 && !scheme.is_null() {
            r.plan_id = guid(*scheme);
            let mut buf = [0u16; 1024];
            let mut len = size_of_val(&buf) as u32;
            if PowerReadFriendlyName(
                null_mut(),
                scheme,
                null(),
                null(),
                buf.as_mut_ptr().cast(),
                &mut len,
            ) == 0
            {
                r.plan = String::from_utf16_lossy(&buf[..(len as usize / 2).min(buf.len())])
                    .trim_end_matches('\0')
                    .trim()
                    .into();
            }
            LocalFree(scheme.cast());
        }
        r.overlay = overlay().unwrap_or_default();
    }
}
unsafe fn asus() -> windows::core::Result<Mode> {
    let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
    let empty = BSTR::new();
    let services = loc.ConnectServer(
        &BSTR::from(r"ROOT\WMI"),
        &empty,
        &empty,
        &empty,
        0,
        &empty,
        None,
    )?;
    CoSetProxyBlanket(
        &services,
        RPC_C_AUTHN_WINNT,
        RPC_C_AUTHZ_NONE,
        None,
        RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
        None,
        EOAC_NONE,
    )?;
    let class = BSTR::from("AsusAtkWmi_WMNB");
    let iter = services.ExecQuery(
        &BSTR::from("WQL"),
        &BSTR::from("SELECT * FROM AsusAtkWmi_WMNB"),
        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
        None,
    )?;
    let mut n = 0;
    let mut row = [None];
    iter.Next(2000, &mut row, &mut n).ok()?;
    let Some(device) = row[0].take() else {
        return Ok(Mode::Unknown);
    };
    let mut path = VARIANT::default();
    device.Get(w!("__PATH"), 0, &mut path, None, None)?;
    let mut cls = None;
    services.GetObject(
        &class,
        WBEM_FLAG_RETURN_WBEM_COMPLETE,
        None,
        Some(&mut cls),
        None,
    )?;
    let Some(cls) = cls else {
        return Ok(Mode::Unknown);
    };
    let mut template = None;
    cls.GetMethod(w!("DSTS"), 0, &mut template, null_mut())?;
    let Some(template) = template else {
        return Ok(Mode::Unknown);
    };
    let input = template.SpawnInstance(0)?;
    input.Put(w!("Device_ID"), 0, &VARIANT::from(0x00120075i32), 0)?;
    let mut output = None;
    services.ExecMethod(
        &BSTR::try_from(&path)?,
        &BSTR::from("DSTS"),
        WBEM_FLAG_RETURN_WBEM_COMPLETE,
        None,
        &input,
        Some(&mut output),
        None,
    )?;
    let Some(output) = output else {
        return Ok(Mode::Unknown);
    };
    let mut status = VARIANT::default();
    output.Get(w!("device_status"), 0, &mut status, None, None)?;
    Ok(Mode::from_asus(u32::try_from(&status)?))
}
pub struct Provider {
    rx: Receiver<(Mode, String)>,
    updated: Instant,
}
impl Provider {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            loop {
                let (mode, text) = match asus() {
                    Ok(m) if m != Mode::Unknown => (m, format!("{m:?}")),
                    Err(e) if matches!(e.code().0 as u32, 0x80070005 | 0x80041003) => {
                        (Mode::Unknown, "Access restricted".into())
                    }
                    _ => (Mode::Unknown, "Unavailable".into()),
                };
                if tx.send((mode, text)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(if mode == Mode::Unknown {
                    30000
                } else {
                    800
                }));
            }
            CoUninitialize();
        });
        Self {
            rx,
            updated: Instant::now(),
        }
    }
    pub fn read(&mut self, r: &mut Reading) {
        poll(r);
        if let Ok((mode, label)) = self.rx.try_recv() {
            self.updated = Instant::now();
            r.asus = mode;
            r.firmware = label
        }
        if self.updated.elapsed() > Duration::from_secs(6) && r.asus != Mode::Unknown {
            r.asus = Mode::Unknown;
            r.firmware = "Timed out".into()
        }
    }
}
