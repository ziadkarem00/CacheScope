use std::{
    ffi::c_void,
    fs::{read_dir, File, OpenOptions},
    io::Read,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
};
type H = *mut c_void;
#[link(name = "kernel32")]
extern "system" {
    fn GetFileInformationByHandle(h: H, data: *mut [u32; 13]) -> i32;
    fn SetFileInformationByHandle(h: H, class: u32, data: *const u8, len: u32) -> i32;
    fn QueryDosDeviceW(name: *const u16, out: *mut u16, len: u32) -> u32;
    fn GetDiskFreeSpaceExW(
        name: *const u16,
        free: *mut u64,
        total: *mut u64,
        available: *mut u64,
    ) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn valid(s: &str) -> bool {
    !s.is_empty()
        && !s.ends_with([' ', '.'])
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-()".contains(&b))
        && !matches!(
            s.to_ascii_lowercase().split('.').next().unwrap().trim(),
            "nul"
                | "aux"
                | "con"
                | "prn"
                | "windows"
                | "program files"
                | "program files (x86)"
                | "programdata"
                | "appdata"
                | "public"
                | "shared"
                | "toolchains"
                | "rustup"
        )
        && !s.to_ascii_lowercase().starts_with("com")
        && !s.to_ascii_lowercase().starts_with("lpt")
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "cargo" | ".cargo" | ".rustup" | "system volume information"
        )
}
pub fn syntax(s: &str) -> bool {
    (s.starts_with("C:\\") || s.starts_with("D:\\"))
        && s.len() < 180
        && s[3..].split('\\').count() >= 2
        && s[3..].split('\\').all(valid)
}
fn local(s: &str) -> bool {
    let mut b = [0; 512];
    if unsafe { QueryDosDeviceW(wide(&s[..2]).as_ptr(), b.as_mut_ptr(), 512) } == 0 {
        return false;
    }
    String::from_utf16_lossy(&b)
        .split('\0')
        .next()
        .unwrap()
        .strip_prefix("\\Device\\HarddiskVolume")
        .is_some_and(|n| n.parse::<u32>().is_ok())
}
pub fn free(s: &str) -> Option<u64> {
    if !syntax(s) || !local(s) {
        return None;
    }
    let mut x = 0;
    (unsafe {
        GetDiskFreeSpaceExW(
            wide(&s[..3]).as_ptr(),
            &mut x,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } != 0)
        .then_some(x)
}
// Open the final component itself. Keep ancestors pinned without delete/write sharing.
fn open(p: &Path, access: u32, share: u32) -> Option<File> {
    let f = OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(0x02200000)
        .open(p)
        .ok()?;
    let m = f.metadata().ok()?;
    // Drive roots commonly carry FILE_ATTRIBUTE_SYSTEM. Reparse and offline
    // checks still apply to the root, and system children remain excluded.
    let reject = if p.parent().is_none() { 0x1440 } else { 0x1444 };
    (m.file_attributes() & reject == 0).then_some(f)
}
fn pin(p: &Path) -> Option<File> {
    let f = open(p, 128, 1)?;
    f.metadata().ok()?.is_dir().then_some(f)
}
fn root(s: &str) -> Option<Vec<File>> {
    if !syntax(s) || !local(s) {
        return None;
    }
    let mut v = vec![];
    for a in Path::new(s)
        .ancestors()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        v.push(pin(a).or_else(|| { eprintln!("Cannot pin {a:?}"); None })?)
    }
    Some(v)
}
pub fn scan(s: &str) -> Option<(Vec<(u64, String)>, usize)> {
    let _pins = root(s)?;
    let mut rows = vec![];
    let mut skipped = 0;
    let mut budget = 200000;
    fn walk(p: &Path, depth: usize, budget: &mut usize, skipped: &mut usize) -> Option<u64> {
        if depth > 48 || *budget == 0 {
            return None;
        }
        *budget -= 1;
        if !valid(p.file_name()?.to_str()?) {
            return None;
        }
        let f = open(p, 128, 1)?;
        let m = f.metadata().ok()?;
        if !m.is_dir() {
            return Some(m.len());
        }
        let mut sum = 0u64;
        for e in read_dir(p).ok()? {
            if let Some(n) = e
                .ok()
                .and_then(|e| walk(&e.path(), depth + 1, budget, skipped))
            {
                sum = sum.saturating_add(n)
            } else {
                *skipped += 1
            }
            if *budget == 0 {
                *skipped += 1;
                break;
            }
        }
        Some(sum)
    }
    for e in read_dir(s).ok()? {
        let Ok(e) = e else {
            skipped += 1;
            continue;
        };
        if let Some(n) = walk(&e.path(), 0, &mut budget, &mut skipped) {
            rows.push((n, e.file_name().into_string().ok()?))
        } else {
            skipped += 1
        }
        if budget == 0 {
            skipped += 1;
            break;
        }
    }
    rows.sort_by(|a, b| b.cmp(a));
    Some((rows, skipped))
}
fn info(f: &File) -> Option<[u32; 13]> {
    let mut b = [0; 13];
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut b) } == 0
        || b[10] != 1
        || b[0] & 0x415 != 0
    {
        return None;
    }
    b[3] = 0;
    b[4] = 0;
    Some(b)
}
fn names(p: &Path) -> Option<Vec<String>> {
    read_dir(p)
        .ok()?
        .map(|e| e.ok()?.file_name().into_string().ok().filter(|s| valid(s)))
        .collect()
}
fn evidence(p: &Path, pins: &mut Vec<File>) -> Option<String> {
    let mut f = open(p, 0x80000000, 1)?;
    info(&f)?;
    if f.metadata().ok()?.len() > 65536 {
        return None;
    }
    let mut t = String::new();
    f.read_to_string(&mut t).ok()?;
    pins.push(f);
    Some(t)
}
pub struct Candidate {
    pub path: PathBuf,
    pub size: u64,
    pub stamp: [u32; 13],
    file: File,
    _pins: Vec<File>,
}
fn suffix<'a>(s: &'a str, prefix: &str, n: usize) -> Option<&'a str> {
    let t = s.strip_prefix(prefix)?;
    (t.len() == n
        && t.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
    .then_some(t)
}
pub fn candidate(s: &str, profile: &str) -> Option<Candidate> {
    if !matches!(profile, "debug" | "release") {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    let mut pins = root(s).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let r = Path::new(s);
    for key in [
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_BUILD_DIR",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "RUSTC_WRAPPER",
    ] {
        if std::env::var_os(key).is_some() {
            { eprintln!("Cache excluded at {}",line!()); return None };
        }
    }
    for a in r.ancestors() {
        for e in read_dir(a).ok().or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})? {
            let n = e.ok().or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?.file_name().into_string().ok().or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?.to_ascii_lowercase();
            if n == ".cargo" || a != r && n == "cargo.toml" {
                { eprintln!("Cache excluded at {}",line!()); return None };
            }
        }
    }
    let manifest = evidence(&r.join("Cargo.toml"), &mut pins).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    if !manifest.starts_with("[package]")
        || manifest.contains("workspace")
        || manifest.contains("path")
        || manifest.contains("build")
    {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    let name = manifest
        .lines()
        .nth(1).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?
        .strip_prefix("name = \"").or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?
        .strip_suffix('"').or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    pins.push(pin(&r.join("src")).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?);
    evidence(&r.join("src/main.rs"), &mut pins).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let target = r.join("target");
    pins.push(pin(&target).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?);
    if !evidence(&target.join("CACHEDIR.TAG"), &mut pins).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?
        .starts_with("Signature: 8a477f597d28d172789f06886806bc55")
    {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    let dir = target.join(profile);
    pins.push(pin(&dir).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?);
    let lock = open(&dir.join(".cargo-lock"), 0xc0000000, 0).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    info(&lock).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    pins.push(lock);
    // Reject evidence of a shared target or extra output profiles.
    for item in names(&target).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})? {
        if !matches!(
            item.as_str(),
            "debug" | "release" | "CACHEDIR.TAG" | ".rustc_info.json"
        ) {
            { eprintln!("Cache excluded at {}",line!()); return None };
        }
    }
    for item in names(&dir).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})? {
        if !matches!(
            item.as_str(),
            ".cargo-lock" | ".fingerprint" | "deps" | "examples" | "build" | "incremental"
        ) && !["exe", "d", "pdb"]
            .iter()
            .any(|ext| item == format!("{name}.{ext}"))
        {
            { eprintln!("Cache excluded at {}",line!()); return None };
        }
    }
    let binary = open(&dir.join(format!("{name}.exe")), 128, 1).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    info(&binary).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    pins.push(binary);
    let dep = evidence(&dir.join(format!("{name}.d")), &mut pins).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    if dep.trim()
        != format!(
            "{}: {}",
            dir.join(format!("{name}.exe")).display(),
            r.join("src\\main.rs").display()
        )
    {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    let inc = dir.join("incremental");
    pins.push(pin(&inc).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?);
    let entries = names(&inc).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let [entry] = entries.as_slice() else {
        { eprintln!("Cache excluded at {}",line!()); return None };
    };
    suffix(entry, &format!("{name}-"), 13).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let unit = inc.join(entry);
    pins.push(pin(&unit).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?);
    let contents = names(&unit).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    if contents.len() != 2 {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    let session = contents
        .iter()
        .find(|x| x.starts_with("s-") && !x.ends_with(".lock")).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let parts = session.split('-').collect::<Vec<_>>();
    if parts.len() != 4 {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    suffix(parts[1], "", 10).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    suffix(parts[2], "", 7).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    suffix(parts[3], "", 25).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let l = open(
        &unit.join(format!("s-{}-{}.lock", parts[1], parts[2])),
        0x80000000,
        0,
    ).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    info(&l).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    pins.push(l);
    let folder = unit.join(session);
    pins.push(pin(&folder).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?);
    let path = folder.join("dep-graph.bin");
    let mut file = open(&path, 0x80010000, 0).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let stamp = info(&file).or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    let size = file.metadata().ok().or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?.len();
    let mut header = [0; 4];
    file.read_exact(&mut header).ok().or_else(|| {eprintln!("Unavailable evidence at {}",line!()); None})?;
    if size < 256 || &header != b"RSIC" {
        { eprintln!("Cache excluded at {}",line!()); return None };
    }
    Some(Candidate {
        path,
        size,
        stamp,
        file,
        _pins: pins,
    })
}
impl Candidate {
    pub fn remove(self) -> bool {
        if info(&self.file) != Some(self.stamp) {
            return false;
        }
        unsafe { SetFileInformationByHandle(self.file.as_raw_handle(), 4, &1u8, 1) != 0 }
    }
}
#[test]
fn paths() {
    for p in [
        r"E:\dev\demo",
        r"\\host\dev\demo",
        r"\\?\C:\dev\demo",
        r"D:\..\demo",
        r"C:\Windows\foo",
        r"C:\dev\shared",
        r"C:\dev\x:ads",
    ] {
        assert!(!syntax(p))
    }
    assert!(syntax(r"D:\dev\demo"));
}
