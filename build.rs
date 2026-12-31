//! Only Windows needs anything here.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/windows");
    let var = |name| std::env::var(name).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    // Windows gives the main thread 1 MB and macOS 8. Deep views need the same room.
    println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    // As a resource, because joining manifests needs mt.exe, which only exists on Windows.
    // GPUI adds its own manifest when it is built on Windows. Twice would not link.
    let text = (!var("HOST").contains("windows"))
        .then(|| std::fs::read("assets/windows/adora.manifest.xml").expect("manifest"));
    if text.is_some() {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    }
    let icon = std::fs::read("assets/windows/adora.ico").expect("icon");
    let file = std::path::Path::new(&var("OUT_DIR")).join("adora.res");
    std::fs::write(&file, resource(text.as_deref(), &icon)).expect("resource");
    println!("cargo:rustc-link-arg-bins={}", file.display());
}
/// A .res file: an empty entry that marks the format, the manifest and the program icon.
fn resource(manifest: Option<&[u8]>, icon: &[u8]) -> Vec<u8> {
    let entry = |kind: u16, name: u16, flags: u16, language: u16, data: &[u8]| {
        let mut out = vec![];
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(32u32.to_le_bytes());
        for v in [0xffff, kind, 0xffff, name] {
            out.extend(v.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        out.extend(flags.to_le_bytes());
        out.extend(language.to_le_bytes());
        out.extend([0; 8]);
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
        out
    };
    let mut out = entry(0, 0, 0, 0, &[]);
    if let Some(text) = manifest {
        out.extend(entry(24, 1, 0x30, 0x409, text));
    }
    // The group keeps the header of the .ico, with a number in place of each file offset.
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut group = icon[..6].to_vec();
    for n in 0..count {
        let e = &icon[6 + 16 * n as usize..][..16];
        let at = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
        out.extend(entry(3, n + 1, 0x1010, 0x409, &icon[at(12)..][..at(8)]));
        group.extend(&e[..12]);
        group.extend((n + 1).to_le_bytes());
    }
    out.extend(entry(14, 1, 0x1030, 0x409, &group));
    out
}
