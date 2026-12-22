//! A read-only COM stream for exactly one requested byte range. WebView2
//! can read it from another thread, so the seek position is synchronized.
use std::{
    ffi::c_void,
    fs::File,
    io::{Read, Seek, SeekFrom},
    sync::Mutex,
};
use windows::{
    core::{Ref, Result, HRESULT},
    Win32::{Foundation::*, System::Com::*},
};
#[windows_core::implement(IStream)]
struct Slice {
    state: Mutex<(File, u64)>,
    offset: u64,
    length: u64,
}
pub fn range(file: File, start: u64, end: u64) -> IStream {
    Slice {
        state: Mutex::new((file, 0)),
        offset: start,
        length: end - start,
    }
    .into()
}
impl ISequentialStream_Impl for Slice_Impl {
    fn Read(&self, out: *mut c_void, count: u32, read: *mut u32) -> HRESULT {
        if !read.is_null() {
            unsafe { *read = 0 }
        }
        if count == 0 {
            return S_OK;
        }
        if out.is_null() {
            return E_POINTER;
        }
        let Ok(mut state) = self.state.lock() else {
            return E_FAIL;
        };
        let (file, pos) = &mut *state;
        let len = self.length.saturating_sub(*pos).min(count as u64) as usize;
        if len == 0 {
            return S_FALSE;
        }
        let dst = unsafe { std::slice::from_raw_parts_mut(out.cast::<u8>(), len) };
        if file
            .seek(SeekFrom::Start(self.offset + *pos))
            .and_then(|_| file.read_exact(dst))
            .is_err()
        {
            return STG_E_READFAULT;
        }
        *pos += len as u64;
        if !read.is_null() {
            unsafe { *read = len as u32 }
        }
        if len == count as usize {
            S_OK
        } else {
            S_FALSE
        }
    }
    fn Write(&self, _: *const c_void, _: u32, _: *mut u32) -> HRESULT {
        STG_E_ACCESSDENIED
    }
}
impl IStream_Impl for Slice_Impl {
    fn Seek(&self, delta: i64, origin: STREAM_SEEK, new_pos: *mut u64) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| E_FAIL)?;
        let base = match origin {
            STREAM_SEEK_SET => 0,
            STREAM_SEEK_CUR => state.1,
            STREAM_SEEK_END => self.length,
            _ => return Err(E_INVALIDARG.into()),
        };
        state.1 = base
            .checked_add_signed(delta)
            .ok_or(STG_E_INVALIDFUNCTION)?;
        if !new_pos.is_null() {
            unsafe { *new_pos = state.1 }
        }
        Ok(())
    }
    fn Stat(&self, out: *mut STATSTG, _: &STATFLAG) -> Result<()> {
        if out.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe {
            out.write(STATSTG {
                r#type: STGTY_STREAM.0 as u32,
                cbSize: self.length,
                ..Default::default()
            })
        };
        Ok(())
    }
    fn Commit(&self, _: &STGC) -> Result<()> {
        Ok(())
    }
    fn Revert(&self) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Clone(&self) -> Result<IStream> {
        Err(E_NOTIMPL.into())
    }
    fn SetSize(&self, _: u64) -> Result<()> {
        Err(STG_E_ACCESSDENIED.into())
    }
    fn CopyTo(&self, _: Ref<'_, IStream>, _: u64, _: *mut u64, _: *mut u64) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_reads_and_seek() {
        unsafe {
            let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            std::fs::write(&path, b"abtestxy").unwrap();
            let stream = range(File::open(&path).unwrap(), 2, 6);
            let mut bytes = [0u8; 10];
            let mut n = 0;
            assert_eq!(
                stream.Read(bytes.as_mut_ptr().cast(), 10, Some(&mut n)),
                S_FALSE
            );
            assert_eq!(&bytes[..n as usize], b"test");
            stream.Seek(-2, STREAM_SEEK_END, None).unwrap();
            assert_eq!(
                stream.Read(bytes.as_mut_ptr().cast(), 2, Some(&mut n)),
                S_OK
            );
            assert_eq!(&bytes[..2], b"st");
            assert!(stream.Seek(-1, STREAM_SEEK_SET, None).is_err());
            drop(stream);
            std::fs::remove_file(path).unwrap();
        }
    }
}
