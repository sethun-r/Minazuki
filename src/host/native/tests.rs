//! A real layered child HWND in place of Explorer. Each backend gets a
//! fresh process so the test can measure the whole tree with settings closed.
use super::*;
use crate::host::{
    platform::{Tray, Window},
    web,
};
use minazuki::catalog::Store;
use std::{
    env, fs,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[test]
#[ignore = "Requires a Windows desktop. Run tests/Memory.ps1 for both backends"]
fn renderer_memory() -> Result<()> {
    let root = env::temp_dir().join(format!("minazuki-test-{}", uuid::Uuid::new_v4()));
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let result = exercise(&root);
    unsafe { CoUninitialize() }
    let _ = fs::remove_dir_all(root);
    result
}

fn exercise(root: &Path) -> Result<()> {
    let _tray = Tray::new()?;
    let parent = Window::create(
        null_mut(),
        WS_POPUP | WS_CLIPCHILDREN,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        "Minazuki test",
    )?;
    let child = Window::create(
        parent.0,
        WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
        WS_EX_LAYERED | WS_EX_NOACTIVATE,
        "",
    )?;
    unsafe {
        ensure!(
            SetLayeredWindowAttributes(child.0, 0, 255, LWA_ALPHA) != 0,
            "Failed to set child opacity"
        );
        for h in [parent.0, child.0] {
            ensure!(
                SetWindowPos(
                    h,
                    null_mut(),
                    0,
                    0,
                    1920,
                    1080,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                ) != 0,
                "Failed to size the test surface"
            );
        }
    }
    assert_eq!(size(child.0)?, [1920, 1080]);
    let mut o = Options::default();
    if env::var("MINAZUKI_BACKEND").as_deref() == Ok("web") {
        let store = Store::new(root.join("papers"))?;
        let env = web::environment(&root.join("profile"))?;
        let mut page = web::Page::open(&env, child.0, false, &store)?;
        let mut painted = false;
        return sample(|| {
            while let Ok(c) = page.rx.try_recv() {
                println!("WEBVIEW {} {}", c.kind, c.message);
                match c.kind.as_str() {
                    "ready" => {
                        page.loaded();
                        page.update(serde_json::json!({"type":"scene","paper":null,"settings":o.sliders,"neutral":true,"red":false,"paused":false}).to_string());
                    }
                    "painted" => painted = true,
                    "hostError" | "error" => anyhow::bail!("Renderer unavailable. {}", c.message),
                    _ => (),
                }
            }
            Ok(painted)
        });
    }
    // WARP keeps the graphics test reproducible on runners without a GPU.
    let mut scene = Native::on_driver(child.0, &o, false, false, D3D_DRIVER_TYPE_WARP)?;
    sample(|| {
        if scene.deadline().is_some_and(|t| t <= Instant::now()) {
            scene.paint()?;
        }
        Ok(true)
    })?;
    // Readback allocates a staging buffer, so do it after the sample.
    assert_eq!(pixels(&mut scene)?.0, 0);
    scene.configure(&o, true, false)?;
    scene.frame.advance(scene.settings, 3.6);
    assert!(pixels(&mut scene)?.1 > 10000);
    scene.configure(&o, false, false)?;
    scene.frame.advance(scene.settings, 2.6);
    assert_eq!(pixels(&mut scene)?.0, 0);
    scene.configure(&o, true, false)?;
    scene.frame.advance(scene.settings, 1.1);
    assert_eq!(scene.frame.state, 1);
    scene.configure(&o, false, false)?;
    scene.frame.advance(scene.settings, 2.6);
    assert_eq!(pixels(&mut scene)?.0, 0);
    let grid = scene.gpu.cells.size;
    o.slider("size", 9);
    o.neutral = false;
    scene.configure(&o, false, true)?;
    scene.paint()?;
    assert_ne!(grid, scene.gpu.cells.size);
    assert!(pixels(&mut scene)?.0 > 1000);
    assert!(scene.deadline().is_none());
    Ok(())
}

fn sample(mut render: impl FnMut() -> Result<bool>) -> Result<()> {
    let marker = env::var_os("MINAZUKI_SAMPLE").map(PathBuf::from);
    let start = Instant::now();
    let mut ready = None;
    let mut sampling = false;
    let mut msg = MSG::default();
    while start.elapsed() < Duration::from_secs(50) {
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if render()? && ready.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(3) {
            let Some(file) = &marker else { return Ok(()) };
            if !sampling {
                let tmp = file.with_extension("tmp");
                fs::write(&tmp, std::process::id().to_string())?;
                fs::rename(tmp, file)?;
                sampling = true;
            } else if !file.exists() {
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    anyhow::bail!("Timed out waiting for rendering or memory sampling")
}

fn pixels(scene: &mut Native) -> Result<(usize, usize)> {
    unsafe {
        let gpu = &mut scene.gpu;
        gpu.draw(&mut scene.frame);
        let back: ID3D11Texture2D = gpu.swap.GetBuffer(0)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as _;
        desc.MiscFlags = 0;
        let mut copy = None;
        gpu.dev.CreateTexture2D(&desc, None, Some(&mut copy))?;
        let copy = copy.context("No staging buffer")?;
        gpu.ctx.CopyResource(&copy, &back);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let (mut lit, mut rgb, mut red) = (0, 0, 0);
        for y in 0..desc.Height as usize {
            let data = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
            for p in std::slice::from_raw_parts(data, desc.Width as usize * 4).chunks_exact(4) {
                lit += usize::from(p[0] > 8);
                rgb += usize::from(p[0] != p[1] || p[0] != p[2]);
                red += usize::from(p[0] as u16 > 2 * p[1] as u16 + 10);
            }
        }
        gpu.ctx.Unmap(&copy, 0);
        println!(
            "NATIVE state {} lit {lit} colored {rgb} red {red}",
            scene.frame.state
        );
        ensure!(lit > 10000, "Built-in scene is blank");
        Ok((rgb, red))
    }
}
