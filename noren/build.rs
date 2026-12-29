// Embeds the manifest, the icon, the version and the seven languages. The writing of resources is Zakki's.
use std::{env, fs, path::Path};

/// The red one first: that is the one Windows shows for the program. The others by the themes, see `logo.rs`.
const LOGOS: [&str; 8] = ["noren.ico", "assets/logo/Pine.ico", "assets/logo/Dusk.ico", "assets/logo/Snow.ico", "assets/logo/Sakura.ico", "assets/logo/Umi.ico", "assets/logo/Momiji.ico", "assets/logo/Sumi.ico"];
fn main() {
    for f in ["build.rs", "noren.manifest", "noren.ico", "assets/logo"] { println!("cargo:rerun-if-changed={f}"); }
    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\noren.manifest");
    let res = Path::new(&env::var("OUT_DIR").unwrap()).join("noren.res");
    fs::write(&res, resources(&LOGOS.map(|f| fs::read(f).unwrap()))).unwrap();
    println!("cargo:rustc-link-arg-bins={}", res.display());
    // Look for DLLs in System32 only, never beside the exe, which may sit in a downloads folder.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    if !env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default().split(',').any(|f| f == "crt-static") { panic!("build with -C target-feature=+crt-static, as .cargo/config.toml does"); }
    words();
}
/// Every text of `lang/*.json`: the keys in order, and each language's texts in the same order. An empty one is missing.
fn words() {
    println!("cargo:rerun-if-changed=lang");
    let all: Vec<(&str, serde_json::Map<String, serde_json::Value>)> = ["en", "de", "es", "ru", "zh", "ja", "ko"].iter().map(|l| (*l, serde_json::from_str(&fs::read_to_string(format!("lang/{l}.json")).unwrap()).unwrap_or_else(|e| panic!("lang/{l}.json: {e}")))).collect();
    let mut keys: Vec<&str> = all.iter().flat_map(|l| l.1.keys().map(|k| k.as_str())).collect();
    keys.sort_unstable();
    keys.dedup();
    let out = |name: &str, s: String| fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(name), s).unwrap();
    for (l, t) in &all {
        let text = |k: &&str| match t.get(*k) { Some(serde_json::Value::String(s)) => s.clone(), Some(serde_json::Value::Array(a)) => a.iter().map(|f| f.as_str().unwrap()).collect::<Vec<_>>().join("\u{1}"), _ => String::new() };
        out(&format!("words.{l}"), keys.iter().map(text).collect::<Vec<_>>().join("\0"));
    }
    out("words.keys", keys.join("\0"));
}
fn resources(all: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![];
    resource(&mut out, 0, 0, &[]);
    let mut next = 1u16; for (g, ico) in all.iter().enumerate() {
    let mut group = ico[..6].to_vec();
    for i in 0..u16::from_le_bytes([ico[4], ico[5]]) {
        let e = &ico[6 + i as usize * 16..][..16];
        let n = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
        resource(&mut out, 3, next, &ico[n(12)..n(12) + n(8)]);
        group.extend(&e[..12]);
        group.extend(next.to_le_bytes()); next += 1;
    }
    resource(&mut out, 14, g as u16 + 1, &group);
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let v: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
    let (hi, lo) = (v[0] << 16 | v[1], v[2] << 16);
    let fixed: Vec<u8> = [0xfeef_04bd, 0x10000, hi, lo, hi, lo, 0x3f, 0, 0x40004, 1, 0, 0, 0].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let text = |k: &str, s: &str| node(k, 1, s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect(), &[]);
    // Only `build.ps1 -Release` makes what other people get. Everything else is a trial and says so, in its properties and in the settings.
    println!("cargo:rerun-if-env-changed=NOREN_RELEASE"); let shown = if env::var_os("NOREN_RELEASE").is_none() { "Noren (trial)" } else { "Noren" };
    let strings = [text("CompanyName", "invictus-1"), text("FileDescription", shown), text("FileVersion", &version), text("LegalCopyright", "© 2026 invictus-1. GPLv3"), text("OriginalFilename", "Noren.exe"), text("ProductName", shown), text("ProductVersion", &version)];
    let table = node("StringFileInfo", 1, vec![], &[node("040904b0", 1, vec![], &strings)]);
    let lang = node("VarFileInfo", 1, vec![], &[node("Translation", 0, vec![0x09, 0x04, 0xb0, 0x04], &[])]);
    resource(&mut out, 16, 1, &node("VS_VERSION_INFO", 0, fixed, &[table, lang]));
    out
}
/// One node of a version resource. Text lengths count characters, others bytes.
fn node(key: &str, text: u16, value: Vec<u8>, kids: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b.extend(key.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()));
    pad(&mut b);
    b.extend(&value);
    for k in kids { pad(&mut b); b.extend(k); }
    let (all, len) = (b.len() as u16, value.len() as u16 / if text == 1 { 2 } else { 1 });
    b[..2].copy_from_slice(&all.to_le_bytes());
    b[2..4].copy_from_slice(&len.to_le_bytes());
    b[4..6].copy_from_slice(&text.to_le_bytes());
    b
}

fn resource(out: &mut Vec<u8>, ty: u16, id: u16, data: &[u8]) {
    for v in [data.len() as u32, 32, 0xffff | (ty as u32) << 16, 0xffff | (id as u32) << 16, 0, 0x0409_0000, 0, 0] { out.extend(v.to_le_bytes()); }
    out.extend(data);
    pad(out);
}

fn pad(b: &mut Vec<u8>) { while b.len() % 4 != 0 { b.push(0); } }
