//! Host runtime introspection exposed through the `Runtime.*` builtin namespace.
//!
//! Probes are cached because some platform queries (notably GPU discovery on
//! macOS and Windows) spawn a helper process. Missing hardware or restricted
//! environments yield empty lists/zero counters instead of failing the program.

use serde_json::{json, Map, Value as JsonValue};
use std::sync::OnceLock;

pub const LANGUAGE_VERSION: &str = env!("CARGO_PKG_VERSION");

fn cached_json(slot: &'static OnceLock<JsonValue>, init: impl FnOnce() -> JsonValue) -> JsonValue {
    slot.get_or_init(init).clone()
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn cpu_features() -> Vec<String> {
    let mut features = Vec::new();
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("sse2") { features.push("sse2".to_string()); }
        if std::arch::is_x86_feature_detected!("sse4.2") { features.push("sse4.2".to_string()); }
        if std::arch::is_x86_feature_detected!("avx") { features.push("avx".to_string()); }
        if std::arch::is_x86_feature_detected!("avx2") { features.push("avx2".to_string()); }
        if std::arch::is_x86_feature_detected!("fma") { features.push("fma".to_string()); }
        if std::arch::is_x86_feature_detected!("avx512f") { features.push("avx512f".to_string()); }
    }
    #[cfg(target_arch = "aarch64")]
    {
        features.push("neon".to_string());
        if std::arch::is_aarch64_feature_detected!("dotprod") { features.push("dotprod".to_string()); }
        if std::arch::is_aarch64_feature_detected!("sve") { features.push("sve".to_string()); }
    }
    features
}

fn cpu_brand() -> String {
    #[cfg(target_os = "linux")]
    if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in text.lines() {
            if let Some((key, value)) = line.split_once(':') {
                if key.trim() == "model name" || key.trim() == "Hardware" {
                    let value = value.trim();
                    if !value.is_empty() { return value.to_string(); }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(text) = command_stdout("sysctl", &["-n", "machdep.cpu.brand_string"])
        .or_else(|| command_stdout("sysctl", &["-n", "hw.model"]))
    {
        let value = text.trim();
        if !value.is_empty() { return value.to_string(); }
    }
    #[cfg(windows)]
    if let Ok(value) = std::env::var("PROCESSOR_IDENTIFIER") {
        if !value.trim().is_empty() { return value.trim().to_string(); }
    }
    format!("{} {}", std::env::consts::ARCH, std::env::consts::OS)
}

fn target_triple() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    { return "aarch64-apple-darwin"; }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    { return "x86_64-apple-darwin"; }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    { return "x86_64-unknown-linux-gnu"; }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "musl"))]
    { return "x86_64-unknown-linux-musl"; }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    { return "aarch64-unknown-linux-gnu"; }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "musl"))]
    { return "aarch64-unknown-linux-musl"; }
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    { return "x86_64-pc-windows-msvc"; }
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "gnu"))]
    { return "x86_64-pc-windows-gnu"; }
    #[cfg(all(target_os = "windows", target_arch = "aarch64", target_env = "msvc"))]
    { return "aarch64-pc-windows-msvc"; }
    #[cfg(all(target_os = "windows", target_arch = "x86", target_env = "msvc"))]
    { return "i686-pc-windows-msvc"; }
    #[allow(unreachable_code)]
    { "unknown" }
}

pub fn platform() -> JsonValue {
    json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "family": std::env::consts::FAMILY,
        "endian": if cfg!(target_endian = "little") { "little" } else { "big" },
        "pointer_bits": usize::BITS,
        "target": target_triple(),
    })
}

pub fn cpu() -> JsonValue {
    static CACHED: OnceLock<JsonValue> = OnceLock::new();
    cached_json(&CACHED, || {
        let logical = std::thread::available_parallelism().map_or(1, |n| n.get());
        json!({
            "arch": std::env::consts::ARCH,
            "logical_cores": logical,
            "brand": cpu_brand(),
            "features": cpu_features(),
            "simd_baseline": if cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) { "vector-baseline+runtime-dispatch" } else { "scalar" },
        })
    })
}

#[cfg(target_os = "linux")]
fn memory_linux() -> (u64, u64) {
    let mut total = 0u64;
    let mut available = 0u64;
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let Some(key) = parts.next() else { continue };
            let Some(value) = parts.next().and_then(|v| v.parse::<u64>().ok()) else { continue };
            match key {
                "MemTotal:" => total = value.saturating_mul(1024),
                "MemAvailable:" => available = value.saturating_mul(1024),
                "MemFree:" if available == 0 => available = value.saturating_mul(1024),
                _ => {}
            }
        }
    }
    (total, available.min(total))
}

#[cfg(target_os = "macos")]
fn memory_macos() -> (u64, u64) {
    let total = command_stdout("sysctl", &["-n", "hw.memsize"])
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let page = command_stdout("sysctl", &["-n", "hw.pagesize"])
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(4096);
    let mut available = 0u64;
    if let Some(text) = command_stdout("vm_stat", &[]) {
        let mut free = 0u64;
        let mut inactive = 0u64;
        let mut speculative = 0u64;
        let mut purgeable = 0u64;
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else { continue };
            let value = value.trim().trim_end_matches('.').parse::<u64>().unwrap_or(0);
            match key.trim() {
                "Pages free" => free = value,
                "Pages inactive" => inactive = value,
                "Pages speculative" => speculative = value,
                "Pages purgeable" => purgeable = value,
                _ => {}
            }
        }
        available = free.saturating_add(inactive).saturating_add(speculative).saturating_add(purgeable).saturating_mul(page);
    }
    (total, available.min(total))
}

#[cfg(windows)]
#[repr(C)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[cfg(windows)]
extern "system" {
    fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
}

#[cfg(windows)]
fn memory_windows() -> (u64, u64) {
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
        (status.total_phys, status.avail_phys.min(status.total_phys))
    } else {
        (0, 0)
    }
}

pub fn memory() -> JsonValue {
    static CACHED: OnceLock<JsonValue> = OnceLock::new();
    cached_json(&CACHED, || {
        #[cfg(target_os = "linux")]
        let (total, available) = memory_linux();
        #[cfg(target_os = "macos")]
        let (total, available) = memory_macos();
        #[cfg(windows)]
        let (total, available) = memory_windows();
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (total, available) = (0u64, 0u64);
        json!({
            "total_bytes": total,
            "available_bytes": available,
            "used_bytes": total.saturating_sub(available),
        })
    })
}

fn disk_entry(mount: &str, source: &str, total: u64, available: u64) -> JsonValue {
    json!({
        "mount": mount,
        "source": source,
        "total_bytes": total,
        "available_bytes": available,
        "used_bytes": total.saturating_sub(available),
    })
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn disks_unix() -> Vec<JsonValue> {
    let mut disks = Vec::new();
    let Some(text) = command_stdout("df", &["-kP"]) else { return disks };
    for line in text.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let source = fields.next().unwrap_or("");
        let blocks = fields.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let _used = fields.next();
        let available = fields.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let _capacity = fields.next();
        let mount_start = source.len() + fields.clone().map(|f| f.len() + 1).sum::<usize>() + 1;
        let mount = line.get(mount_start..).unwrap_or("").trim();
        if mount.is_empty() || blocks == 0 {
            continue;
        }
        disks.push(disk_entry(mount, source, blocks.saturating_mul(1024), available.saturating_mul(1024)));
    }
    disks
}

#[cfg(windows)]
fn disks_windows() -> Vec<JsonValue> {
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    extern "system" {
        fn GetLogicalDriveStringsW(length: u32, buffer: *mut u16) -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn GetDiskFreeSpaceExW(root: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }
    let mut disks = Vec::new();
    let mut buffer = vec![0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(buffer.len() as u32, buffer.as_mut_ptr()) } as usize;
    if len == 0 || len > buffer.len() {
        return disks;
    }
    let mut start = 0usize;
    while start < len {
        let end = buffer[start..len].iter().position(|&c| c == 0).map_or(len, |p| start + p);
        if end == start {
            break;
        }
        let root = &buffer[start..=end];
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        // 3 = fixed, 4 = remote, 2 = removable. Skip CD-ROM/unknown.
        if matches!(kind, 2 | 3 | 4) {
            let mut available = 0u64;
            let mut total = 0u64;
            let mut free = 0u64;
            if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut available, &mut total, &mut free) } != 0 {
                let mount: String = String::from_utf16_lossy(&root[..end - start]);
                disks.push(json!({
                    "mount": mount,
                    "source": mount,
                    "total_bytes": total,
                    "available_bytes": available,
                    "used_bytes": total.saturating_sub(available),
                }));
            }
        }
        start = end + 1;
    }
    disks
}

pub fn disks() -> JsonValue {
    static CACHED: OnceLock<JsonValue> = OnceLock::new();
    cached_json(&CACHED, || {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let disks = disks_unix();
        #[cfg(windows)]
        let disks = disks_windows();
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let disks: Vec<JsonValue> = Vec::new();
        JsonValue::Array(disks)
    })
}

fn parse_nvidia_smi() -> Vec<JsonValue> {
    let Some(text) = command_stdout("nvidia-smi", &["--query-gpu=name,memory.total", "--format=csv,noheader"]) else {
        return Vec::new();
    };
    text.lines().filter_map(|line| {
        let mut parts = line.splitn(2, ',').map(str::trim);
        let name = parts.next().filter(|v| !v.is_empty())?;
        let memory = parts.next().unwrap_or("");
        Some(json!({"name": name, "vendor": "nvidia", "memory": memory, "backend": "nvidia-smi"}))
    }).collect()
}

pub fn gpus() -> JsonValue {
    static CACHED: OnceLock<JsonValue> = OnceLock::new();
    cached_json(&CACHED, || {
        let mut gpus = parse_nvidia_smi();
        if gpus.is_empty() {
            #[cfg(target_os = "linux")]
            {
                if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
                    let mut names: Vec<_> = entries.flatten().filter_map(|entry| {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        if !name.starts_with("card") || name.contains('-') { return None; }
                        let vendor = std::fs::read_to_string(entry.path().join("device/vendor")).ok()?.trim().to_string();
                        let device = std::fs::read_to_string(entry.path().join("device/device")).ok()?.trim().to_string();
                        let label = std::fs::read_to_string(entry.path().join("device/name")).ok()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| format!("{vendor}:{device}"));
                        Some((name, label, vendor))
                    }).collect();
                    names.sort_by(|a, b| a.0.cmp(&b.0));
                    for (name, label, vendor) in names {
                        gpus.push(json!({"name": label, "vendor": vendor, "path": format!("/sys/class/drm/{name}"), "backend": "sysfs"}));
                    }
                }
            }
            #[cfg(target_os = "macos")]
            if let Some(text) = command_stdout("system_profiler", &["SPDisplaysDataType"]) {
                let mut current: Option<String> = None;
                for line in text.lines() {
                    let trimmed = line.trim();
                    if let Some(value) = trimmed.strip_prefix("Chipset Model:") {
                        if let Some(name) = current.take() { gpus.push(json!({"name": name, "vendor": "", "backend": "system_profiler"})); }
                        current = Some(value.trim().to_string());
                    }
                }
                if let Some(name) = current { gpus.push(json!({"name": name, "vendor": "", "backend": "system_profiler"})); }
            }
        }
        JsonValue::Array(gpus)
    })
}

pub fn version() -> JsonValue {
    JsonValue::String(LANGUAGE_VERSION.to_string())
}

pub fn info() -> JsonValue {
    let mut map = Map::new();
    map.insert("version".into(), version());
    map.insert("language".into(), JsonValue::String(format!("wang/{LANGUAGE_VERSION}")));
    map.insert("platform".into(), platform());
    map.insert("cpu".into(), cpu());
    map.insert("memory".into(), memory());
    map.insert("gpus".into(), gpus());
    map.insert("disks".into(), disks());
    JsonValue::Object(map)
}

pub fn call(name: &str) -> Option<JsonValue> {
    Some(match name {
        "Runtime.Version" => version(),
        "Runtime.Platform" => platform(),
        "Runtime.Cpu" => cpu(),
        "Runtime.Memory" => memory(),
        "Runtime.Disks" => disks(),
        "Runtime.Gpus" => gpus(),
        "Runtime.Info" => info(),
        _ => return None,
    })
}