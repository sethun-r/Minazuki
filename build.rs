//! Derive native shader bytecode from the same shader source used by the
//! settings preview. Only SDK tools run at build time. No compiler ships.
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn block<'a>(source: &'a str, name: &str) -> &'a str {
    let (_, rest) = source
        .split_once(&format!("const {name}="))
        .unwrap_or_else(|| panic!("Missing shader {name}"));
    rest.split(char::from(96)).nth(1).expect("shader source")
}
fn hlsl(name: &str) -> String {
    let source = include_str!("wallpaper/shaders/field.js");
    let common = block(source, "header");
    let helpers = &common[common.find("vec3 palette").unwrap()..];
    let body = block(source, name);
    let text = format!("{}\n{}\n{}", include_str!("app/scene.hlsl"), helpers, body);
    text.replace(
        "void main(){",
        "float4 pixel(float4 pos:SV_Position, float2 uv:TEXCOORD0):SV_Target {",
    )
    .replace("gl_FragCoord", "pos")
    .replace("const vec3 ice", "static const vec3 ice")
    .replace("vec2(uv.x,1.-uv.y)", "uv")
    .replace("vec3(g)", "float3(g,g,g)")
    .replace("vec3(1.)", "float3(1.,1.,1.)")
    .replace("ivec2", "int2")
    .replace("vec2", "float2")
    .replace("vec3", "float3")
    .replace("vec4", "float4")
    .replace("texture(noiseMap,", "noiseMap.Sample(linearWrap,")
    .replace(
        "texture(actor,a+float2(.006,.005)).a",
        "texture(actor,a+float2(.006,.005)).g",
    )
    .replace(
        "texture(actor,a-float2(.006,.005)).a",
        "texture(actor,a-float2(.006,.005)).g",
    )
    .replace("who.a", "who.g")
    .replace("color=float4(", "return float4(")
    .replace("for(int i=0;i<12;i++)", "[unroll] for(int i=0;i<12;i++)")
}
fn mac_host() {
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("Unsupported macOS target"),
    };
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("Desktop.o");
    println!("cargo:rerun-if-changed=macos");
    let status = std::process::Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-arch",
            arch,
            "-mmacosx-version-min=13.0",
            "-fobjc-arc",
            "-fblocks",
            "-O2",
            "-Wall",
            "-Werror=return-type",
            "-c",
            "macos/Desktop.m",
            "-o",
        ])
        .arg(&object)
        .status()
        .expect("Install the Xcode command-line tools");
    assert!(status.success(), "Failed to compile macOS host");
    println!("cargo:rustc-link-arg-bin=Minazuki={}", object.display());
    for name in [
        "Cocoa",
        "WebKit",
        "CoreGraphics",
        "ApplicationServices",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    println!("cargo:rustc-link-lib=objc");
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        mac_host();
        return;
    }
    for f in [
        "app/scene.hlsl",
        "wallpaper/shaders/field.js",
        "wallpaper/fonts/atlas.js",
        "app/Minazuki.ico",
        "app/Minazuki.rc",
        "app/Minazuki.manifest",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut letters = [0u8; 2880];
    let rows: Vec<_> = include_str!("wallpaper/fonts/atlas.js")
        .split('\'')
        .filter(|s| s.len() == 14 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .collect();
    assert_eq!(rows.len(), 36);
    for (i, s) in rows.iter().enumerate() {
        for y in 0..7 {
            let bits = u8::from_str_radix(&s[2 * y..2 * y + 2], 16).unwrap();
            for x in 0..5 {
                if bits & (16 >> x) != 0 {
                    letters[(y + 1) * 288 + i * 8 + x + 1] = 255
                }
            }
        }
    }
    fs::write(out.join("atlas.r8"), letters).unwrap();
    let sdk = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Windows Kits/10/bin");
    let tools = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64"))
        .filter(|p| p.join("rc.exe").exists() && p.join("fxc.exe").exists())
        .max()
        .unwrap_or_default();
    if cfg!(windows) {
        let res = out.join("Minazuki.res");
        let tool = if tools.as_os_str().is_empty() {
            PathBuf::from("rc.exe")
        } else {
            tools.join("rc.exe")
        };
        let result = std::process::Command::new(tool)
            .current_dir("app")
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg("Minazuki.rc")
            .status()
            .expect("Install the Windows SDK");
        assert!(result.success(), "Could not compile app resources");
        println!("cargo:rustc-link-arg-bin=Minazuki={}", res.display());
    }
    for name in ["vertex", "fluid", "compose", "printASCII"] {
        let shader = if name == "vertex" {
            include_str!("app/scene.hlsl").into()
        } else {
            hlsl(name)
        };
        compile(&tools, &out, name, &shader);
    }
}
fn compile(tools: &Path, out: &Path, name: &str, shader: &str) {
    let path = out.join(format!("{name}.hlsl"));
    let compiled = out.join(format!("{name}.cso"));
    fs::write(&path, shader).unwrap();
    if !cfg!(windows) {
        // Cross-target type checks only. The application build requires the SDK.
        fs::write(compiled, []).unwrap();
        return;
    }
    let (entry, profile) = if name == "vertex" {
        ("vertex", "vs_4_0")
    } else {
        ("pixel", "ps_4_0")
    };
    let result = std::process::Command::new(tools.join("fxc.exe"))
        .args(["/nologo", "/O3", "/E", entry, "/T", profile, "/Fo"])
        .arg(compiled)
        .arg(&path)
        .status()
        .expect("Install the Windows SDK shader compiler");
    if !result.success() {
        for (i, line) in shader.lines().enumerate() {
            eprintln!("{} {line}", i + 1)
        }
        panic!("Failed to compile {name}");
    }
}
