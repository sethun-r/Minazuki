//! A real layered child HWND in place of Explorer. Each backend gets a
//! fresh process so the test can measure the whole tree with settings closed.
use super::*;
use crate::host::{platform::Window, web, App, Desktop, Surface};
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
    let mut app = App::new(root.to_path_buf())?;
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
    // Exercise normal launch with a real preview, then let the application's
    // close path release the settings controller and any idle environment.
    let use_web = env::var("MINAZUKI_BACKEND").as_deref() == Ok("web");
    app.options.source = "low".into();
    app.options.web_renderer = use_web;
    app.env = Some(web::environment(&root.join("profile"))?);
    let env = app.env.as_ref().unwrap();
    let settings = Window::settings()?;
    let page = web::Page::open(env, settings.0, true, &app.store)?;
    app.ui = Some((page, settings));
    let surface = if use_web {
        Surface::Web(web::Page::open(env, child.0, false, &app.store)?)
    } else {
        // WARP keeps the graphics test reproducible on runners without a GPU.
        app.state = "Running";
        Surface::Native(Box::new(Native::on_driver(
            child.0,
            &app.options,
            false,
            false,
            D3D_DRIVER_TYPE_WARP,
        )?))
    };
    app.wall = Some((surface, Desktop::test_child(parent.0, child)));
    app.retry = Instant::now() + Duration::from_secs(120);
    let mut preview_ready = None;
    let mut refresh = Instant::now();
    sample(|| {
        if let Some((page, _)) = &mut app.ui {
            while let Ok(c) = page.rx.try_recv() {
                match c.kind.as_str() {
                    "ready" => {
                        page.loaded();
                        preview_ready = Some(Instant::now())
                    }
                    "hostError" => anyhow::bail!("Preview error. {}", c.message),
                    _ => (),
                }
            }
        }
        while let Some(c) = app
            .wall
            .as_ref()
            .and_then(|v| v.0.page())
            .and_then(|p| p.rx.try_recv().ok())
        {
            ensure!(
                !matches!(c.kind.as_str(), "hostError" | "error"),
                "Renderer error. {}",
                c.message
            );
            app.wall_command(c)
        }
        if let Some((Surface::Native(scene), _)) = &mut app.wall {
            if scene.deadline().is_some_and(|t| t <= Instant::now()) {
                scene.paint()?;
            }
        }
        if Instant::now() >= refresh {
            app.refresh();
            refresh = Instant::now() + Duration::from_millis(100);
        }
        if app.ui.is_some()
            && preview_ready.is_some_and(|t| t.elapsed() > Duration::from_millis(1500))
            && app.state == "Running"
        {
            app.close();
            assert_eq!(app.env.is_some(), use_web);
            println!("Closed the settings preview before sampling.");
        }
        Ok(app.ui.is_none() && app.state == "Running")
    })?;
    if use_web {
        return Ok(());
    }
    let Some((Surface::Native(mut scene), _desktop)) = app.wall.take() else {
        anyhow::bail!("Lost native surface");
    };
    let mut o = app.options.clone();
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
