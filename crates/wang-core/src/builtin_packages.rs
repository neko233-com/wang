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
}

const PACKAGES: &[BuiltinPackage] = &[
    BuiltinPackage {
        name: "baseenc",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/baseenc.wang"),
    },
    BuiltinPackage {
        name: "utf8",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/utf8.wang"),
    },
    BuiltinPackage {
        name: "uri",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/uri.wang"),
    },
    BuiltinPackage {
        name: "jsonwire",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/jsonwire.wang"),
    },
    BuiltinPackage {
        name: "bigint",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/bigint.wang"),
    },
    BuiltinPackage {
        name: "soa",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/soa.wang"),
    },
    BuiltinPackage {
        name: "soa_float",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/soa_float.wang"),
    },
    BuiltinPackage {
        name: "binary",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/binary.wang"),
    },
    BuiltinPackage {
        name: "binary_float",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/binary_float.wang"),
    },
    BuiltinPackage {
        name: "framing",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/framing.wang"),
    },
    BuiltinPackage {
        name: "checksum",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/checksum.wang"),
    },
    BuiltinPackage {
        name: "zlib",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/zlib.wang"),
    },
    BuiltinPackage {
        name: "csvbytes",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/csvbytes.wang"),
    },
    BuiltinPackage {
        name: "csvstream",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/csvstream.wang"),
    },
    BuiltinPackage {
        name: "decimal",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/decimal.wang"),
    },
    BuiltinPackage {
        name: "datetime",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/datetime.wang"),
    },
    BuiltinPackage {
        name: "cron",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/cron.wang"),
    },
    BuiltinPackage {
        name: "cli",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/cli.wang"),
    },
    BuiltinPackage {
        name: "stopwatch",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/stopwatch.wang"),
    },
    BuiltinPackage {
        name: "heap",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/heap.wang"),
    },
    BuiltinPackage {
        name: "timer",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/timer.wang"),
    },
    BuiltinPackage {
        name: "flags",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/flags.wang"),
    },
    BuiltinPackage {
        name: "fs",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/fs.wang"),
    },
    BuiltinPackage {
        name: "io",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/io.wang"),
    },
    BuiltinPackage {
        name: "os",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/os.wang"),
    },
    BuiltinPackage {
        name: "sync",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/sync.wang"),
    },
    BuiltinPackage {
        name: "server",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/server.wang"),
    },
    BuiltinPackage {
        name: "yamlconfig",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/yamlconfig.wang"),
    },
    BuiltinPackage {
        name: "png",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/png.wang"),
    },
    BuiltinPackage {
        name: "png_compressed",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/png_compressed.wang"),
    },
    BuiltinPackage {
        name: "ticktrace",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/ticktrace.wang"),
    },
    BuiltinPackage {
        name: "minstd",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/minstd.wang"),
    },
    BuiltinPackage {
        name: "hit2d",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/hit2d.wang"),
    },
    BuiltinPackage {
        name: "wav",
        version: env!("CARGO_PKG_VERSION"),
        source: include_str!("../stdlib/wav.wang"),
    },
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
        for item in catalog["builtin_packages"].as_array().unwrap() {
            let name = item["name"].as_str().unwrap();
            assert!(registered.insert(name), "duplicate catalog entry: {name}");
            let package = lookup(name).unwrap_or_else(|| panic!("unregistered package: {name}"));
            assert_eq!(package.version, env!("CARGO_PKG_VERSION"));
            assert_eq!(
                item["source"],
                format!("crates/wang-core/stdlib/{name}.wang")
            );
            let tests = format!("crates/wang-core/stdlib/tests/{name}.test.wang");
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
            .map(|p| p.file_stem().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(registered.len(), PACKAGES.len());
        assert_eq!(
            registered
                .into_iter()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>(),
            sources
        );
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
