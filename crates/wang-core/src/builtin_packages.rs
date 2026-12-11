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
        name: "datetime",
        version: "0.1.0",
        source: include_str!("../stdlib/datetime.wang"),
    },
    BuiltinPackage {
        name: "cron",
        version: "0.1.0",
        source: include_str!("../stdlib/cron.wang"),
    },
    BuiltinPackage {
        name: "cli",
        version: "0.1.0",
        source: include_str!("../stdlib/cli.wang"),
    },
    BuiltinPackage {
        name: "stopwatch",
        version: "0.1.0",
        source: include_str!("../stdlib/stopwatch.wang"),
    },
    BuiltinPackage {
        name: "fs",
        version: "0.1.0",
        source: include_str!("../stdlib/fs.wang"),
    },
    BuiltinPackage {
        name: "io",
        version: "0.1.0",
        source: include_str!("../stdlib/io.wang"),
    },
    BuiltinPackage {
        name: "os",
        version: "0.1.0",
        source: include_str!("../stdlib/os.wang"),
    },
    BuiltinPackage {
        name: "sync",
        version: "0.1.0",
        source: include_str!("../stdlib/sync.wang"),
    },
    BuiltinPackage {
        name: "server",
        version: "0.1.0",
        source: include_str!("../stdlib/server.wang"),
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
    fn builtins_are_named_and_non_empty() {
        assert!(lookup("datetime").is_some());
        assert!(lookup("cron").is_some());
        assert!(lookup("cli").is_some());
        assert!(lookup("stopwatch").is_some());
        assert!(lookup("fs").is_some());
        assert!(lookup("io").is_some());
        assert!(lookup("os").is_some());
        assert!(lookup("sync").is_some());
        assert!(lookup("server").is_some());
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
