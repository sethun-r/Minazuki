//! Read-only power providers. A stalled WMI query never blocks the window.
use minazuki::brand::Brand;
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
pub fn manufacturer() -> Brand {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let value = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS")
        .and_then(|k| k.get_value::<String, _>("SystemManufacturer"))
        .unwrap_or_default();
    Brand::identify(&value)
}
unsafe fn connect() -> windows::core::Result<IWbemServices> {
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
    Ok(services)
}
unsafe fn query(services: &IWbemServices, brand: Brand) -> windows::core::Result<(Mode, String)> {
    let class = BSTR::from(match brand {
        Brand::Asus => "AsusAtkWmi_WMNB",
        Brand::Lenovo => "LENOVO_GAMEZONE_DATA",
        _ => return Ok((Mode::Unknown, "Unavailable".into())),
    });
    let iter = services.ExecQuery(
        &BSTR::from("WQL"),
        &BSTR::from(format!("SELECT * FROM {class}").as_str()),
        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
        None,
    )?;
    let mut n = 0;
    let mut row = [None];
    iter.Next(2000, &mut row, &mut n).ok()?;
    let Some(device) = row[0].take() else {
        return Ok((Mode::Unknown, "Unavailable".into()));
    };
    let mut path = VARIANT::default();
    device.Get(w!("__PATH"), 0, &mut path, None, None)?;
    if brand == Brand::Lenovo {
        // Legion / LOQ firmware exposes the operation mode as the Data out parameter.
        let mut output = None;
        services.ExecMethod(
            &BSTR::try_from(&path)?,
            &BSTR::from("GetSmartFanMode"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            None,
            Some(&mut output),
            None,
        )?;
        let Some(output) = output else {
            return Ok((Mode::Unknown, "Unavailable".into()));
        };
        let mut data = VARIANT::default();
        output.Get(w!("Data"), 0, &mut data, None, None)?;
        let value = u32::try_from(&data)?;
        let mode = Mode::from_lenovo(value);
        let label = if value == 255 {
            "Custom"
        } else if mode == Mode::Unknown {
            "Unavailable"
        } else {
            brand.title(mode)
        };
        return Ok((mode, label.into()));
    }
    let mut cls = None;
    services.GetObject(
        &class,
        WBEM_FLAG_RETURN_WBEM_COMPLETE,
        None,
        Some(&mut cls),
        None,
    )?;
    let Some(cls) = cls else {
        return Ok((Mode::Unknown, "Unavailable".into()));
    };
    let mut template = None;
    cls.GetMethod(w!("DSTS"), 0, &mut template, null_mut())?;
    let Some(template) = template else {
        return Ok((Mode::Unknown, "Unavailable".into()));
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
        return Ok((Mode::Unknown, "Unavailable".into()));
    };
    let mut status = VARIANT::default();
    output.Get(w!("device_status"), 0, &mut status, None, None)?;
    let mode = Mode::from_asus(u32::try_from(&status)?);
    Ok((
        mode,
        if mode == Mode::Unknown {
            "Unavailable"
        } else {
            brand.title(mode)
        }
        .into(),
    ))
}

pub struct Provider {
    rx: Option<Receiver<(Mode, String)>>,
    // Dropping this handle wakes a sleeping reader when the user changes brands.
    _lifetime: Option<mpsc::Sender<()>>,
    updated: Instant,
}
impl Provider {
    pub fn start(brand: Brand) -> Self {
        if brand.profile().firmware.is_none() {
            return Self {
                rx: None,
                _lifetime: None,
                updated: Instant::now(),
            };
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let (lifetime, stop) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            let mut services = None;
            loop {
                let result = (|| {
                    if services.is_none() {
                        services = Some(connect()?)
                    }
                    query(services.as_ref().unwrap(), brand)
                })();
                let (mode, label) = match result {
                    Ok(info) => info,
                    Err(err) => {
                        services = None;
                        let label = if matches!(err.code().0 as u32, 0x80070005 | 0x80041003) {
                            "Access restricted"
                        } else {
                            "Unavailable"
                        };
                        (Mode::Unknown, label.into())
                    }
                };
                let delay = if mode == Mode::Unknown && label != "Custom" {
                    30000
                } else {
                    800
                };
                if tx.send((mode, label)).is_err() {
                    break;
                }
                if !matches!(
                    stop.recv_timeout(Duration::from_millis(delay)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
            drop(services);
            CoUninitialize();
        });
        Self {
            rx: Some(rx),
            _lifetime: Some(lifetime),
            updated: Instant::now(),
        }
    }
    pub fn read(&mut self, r: &mut Reading) {
        poll(r);
        let Some(rx) = &self.rx else {
            r.firmware_mode = Mode::Unknown;
            r.firmware.clear();
            return;
        };
        if let Ok((mode, label)) = rx.try_recv() {
            self.updated = Instant::now();
            r.firmware_mode = mode;
            r.firmware = label
        }
        if self.updated.elapsed() > Duration::from_secs(6)
            && (r.firmware_mode != Mode::Unknown
                || r.firmware == "Checking"
                || r.firmware == "Custom")
        {
            r.firmware_mode = Mode::Unknown;
            r.firmware = "Timed out".into()
        }
    }
}
