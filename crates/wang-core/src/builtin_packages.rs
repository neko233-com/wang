//! Official packages that are part of the language, not external Git dependencies.
//!
//! The source is embedded into the compiler/VM so `import datetime;`,
//! `import cron;` and `import cli;` work in a fresh project with no
//! `wang.toml` dependency.
//! AOT and Wasm use the same embedded source through the normal loader.
//!
//! Only the standard library belongs here. Database clients, UI kits, and other
//! optional packages stay in independent repositories under `libraries/`.

pub struct BuiltinPackage {
    pub name: &'static str,
    pub version: &'static str,
    pub source: &'static str,
    #[cfg(test)]
    physical_file: &'static str,
}

macro_rules! builtin {
    ($name:literal, $file:literal) => {
        BuiltinPackage {
            name: $name,
            version: env!("CARGO_PKG_VERSION"),
            source: include_str!(concat!("../stdlib/", $file)),
            #[cfg(test)]
            physical_file: $file,
        }
    };
}

const PACKAGES: &[BuiltinPackage] = &[
    builtin!("baseenc", "BaseEnc.wang"),
    builtin!("utf8", "Utf8.wang"),
    builtin!("uri", "Uri.wang"),
    builtin!("jsonwire", "JsonWire.wang"),
    builtin!("bigint", "BigInt.wang"),
    builtin!("soa", "Soa.wang"),
    builtin!("soa_float", "SoaFloat.wang"),
    builtin!("binary", "Binary.wang"),
    builtin!("binary_float", "BinaryFloat.wang"),
    builtin!("framing", "Framing.wang"),
    builtin!("checksum", "Checksum.wang"),
    builtin!("zlib", "Zlib.wang"),
    builtin!("csvbytes", "CsvBytes.wang"),
    builtin!("csvstream", "CsvStream.wang"),
    builtin!("decimal", "Decimal.wang"),
    builtin!("datetime", "DateTime.wang"),
    builtin!("cron", "Cron.wang"),
    builtin!("cli", "Cli.wang"),
    builtin!("stopwatch", "Stopwatch.wang"),
    builtin!("heap", "Heap.wang"),
    builtin!("timer", "Timer.wang"),
    builtin!("flags", "Flags.wang"),
    builtin!("fs", "Fs.wang"),
    builtin!("io", "Io.wang"),
    builtin!("os", "Os.wang"),
    builtin!("sync", "Sync.wang"),
    builtin!("server", "Server.wang"),
    builtin!("yamlconfig", "YamlConfig.wang"),
    builtin!("png", "Png.wang"),
    builtin!("png_compressed", "PngCompressed.wang"),
    builtin!("ticktrace", "TickTrace.wang"),
    builtin!("minstd", "MinStd.wang"),
    builtin!("hit2d", "Hit2D.wang"),
    builtin!("wav", "Wav.wang"),
];

pub fn lookup(name: &str) -> Option<&'static BuiltinPackage> {
    PACKAGES.iter().find(|package| package.name == name)
}

pub fn all() -> &'static [BuiltinPackage] {
    PACKAGES
}

pub fn names() -> impl Iterator<Item = &'static str> {
    PACKAGES.iter().map(|package| package.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_sources_and_runnable_suites() {
        use std::{collections::BTreeSet, fs, path::Path};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../../../libraries/libraries.json")).unwrap();
        let mut registered = BTreeSet::new();
        let mut files = BTreeSet::new();
        for item in catalog["builtin_packages"].as_array().unwrap() {
            let name = item["name"].as_str().unwrap();
            assert!(registered.insert(name), "duplicate catalog entry: {name}");
            let package = lookup(name).unwrap_or_else(|| panic!("unregistered package: {name}"));
            assert_eq!(package.version, env!("CARGO_PKG_VERSION"));
            assert!(files.insert(package.physical_file.to_owned()), "{name}");
            assert_eq!(
                item["source"],
                format!("crates/wang-core/stdlib/{}", package.physical_file)
            );
            let file_stem = package.physical_file.strip_suffix(".wang").unwrap();
            let tests = format!("crates/wang-core/stdlib/tests/{file_stem}.test.wang");
            assert_eq!(item["tests"], tests);
            let source = fs::read_to_string(root.join(tests)).unwrap();
            assert!(
                source.lines().any(|line| line.trim_start().strip_prefix('@')
                    .and_then(|text| text.strip_prefix(crate::ast::test_annotation::TEST))
                    .is_some_and(|tail| tail.is_empty() || tail.starts_with('(')
                        || tail.starts_with(char::is_whitespace))),
                "{name}"
            );
        }
        let sources: BTreeSet<_> = fs::read_dir(root.join("crates/wang-core/stdlib"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "wang"))
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(registered.len(), PACKAGES.len());
        // Embedded by wang-cli's generator, not a registered importable package.
        assert!(files.insert("ByteMsg233.wang".to_owned()));
        assert_eq!(files, sources);
    }

    #[test]
    fn builtins_are_named_and_non_empty() {
        assert!(lookup("baseenc").is_some());
        assert!(lookup("bigint").is_some());
        assert!(lookup("soa").is_some());
        assert!(lookup("binary").is_some());
        assert!(lookup("framing").is_some());
        assert!(lookup("checksum").is_some());
        assert!(lookup("csvstream").is_some());
        assert!(lookup("utf8").is_some());
        assert!(lookup("uri").is_some());
        assert!(lookup("decimal").is_some());
        assert!(lookup("datetime").is_some());
        assert!(lookup("cron").is_some());
        assert!(lookup("cli").is_some());
        assert!(lookup("stopwatch").is_some());
        assert!(lookup("fs").is_some());
        assert!(lookup("flags").is_some());
        assert!(lookup("heap").is_some());
        assert!(lookup("timer").is_some());
        assert!(lookup("io").is_some());
        assert!(lookup("os").is_some());
        assert!(lookup("sync").is_some());
        assert!(lookup("server").is_some());
        assert!(lookup("yamlconfig").is_some());
        assert!(lookup("redis").is_none());
        for package in PACKAGES {
            assert!(!package.source.trim().is_empty(), "{}", package.name);
            assert!(
                package.source.contains(package.name)
                    || package.name == "datetime"
                    || package.name == "stopwatch"
            );
        }
    }
}
