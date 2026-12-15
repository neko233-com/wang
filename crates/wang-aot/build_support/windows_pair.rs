//! Validate private helper ownership in the actual selected Win64 COFF assets
//! before embedding. A reference, local helper or data symbol is not an owner.

use std::{fs, path::Path};

use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol};

#[path = "runtime_selection.rs"]
mod selection;
#[path = "windows_types.rs"]
mod windows_types;
use selection::{selected_index, RUNTIME_TYPES_PREFIX, RUNTIME_X64_WIN_PREFIX};

const ENCODE: &str = "wang_hex_encode";
const DECODE: &str = "wang_hex_decode";
const CHANNEL_OPTION: &str = "wang_channel_try_receive_i64_v1";

pub fn validate(assets: &Path, names: &[String]) -> Result<(), String> {
    for (prefix, required, types_asset) in [
        (RUNTIME_X64_WIN_PREFIX, &[ENCODE, CHANNEL_OPTION][..], false),
        (RUNTIME_TYPES_PREFIX, &[DECODE][..], true),
    ] {
        let Some(index) = selected_index(names.iter().map(String::as_str), prefix) else {
            // Missing companions retain the existing partial-build warning.
            continue;
        };
        let name = &names[index];
        let bytes = fs::read(assets.join(name)).map_err(|e| format!("{name}: {e}"))?;
        let marker = if types_asset {
            let src = assets.with_file_name("src");
            let list = assets.with_file_name("build_support").join("windows_types.inputs");
            Some(windows_types::marker(&src, &list)?)
        } else {
            None
        };
        check_owner(&bytes, required, marker.as_deref()).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

fn check_owner(bytes: &[u8], required: &[&str], marker: Option<&str>) -> Result<(), String> {
    let file = object::File::parse(bytes).map_err(|e| e.to_string())?;
    if file.format() != BinaryFormat::Coff
        || file.kind() != ObjectKind::Relocatable
        || file.architecture() != Architecture::X86_64
    {
        return Err("expected an AMD64 COFF object".into());
    }

    let mut found = vec![false; required.len()];
    let mut found_marker = false;
    for symbol in file.symbols().filter(|s| s.is_global() && s.is_definition()) {
        let name = symbol.name_bytes().map_err(|e| e.to_string())?;
        let is_marker = marker.is_some() && name.starts_with(windows_types::PREFIX.as_bytes());
        if !is_marker && ![ENCODE, DECODE, CHANNEL_OPTION].iter().any(|owner| name == owner.as_bytes()) {
            continue;
        }
        let is_code = symbol
            .section_index()
            .and_then(|i| file.section_by_index(i).ok())
            .is_some_and(|s| s.kind() == object::SectionKind::Text && s.size() != 0);
        let function = !symbol.is_weak() && symbol.kind() == object::SymbolKind::Text && is_code;
        if is_marker {
            if found_marker || !function || marker.map(str::as_bytes) != Some(name) {
                return Err("stale or invalid types source marker".into());
            }
            found_marker = true;
            continue;
        }
        let Some(index) = required.iter().position(|owner| name == owner.as_bytes()) else {
            return Err(format!("unexpected definition of {}", String::from_utf8_lossy(name)));
        };
        if found[index] || !function {
            return Err(format!("expected one external function definition of {}", required[index]));
        }
        found[index] = true;
    }

    for (owner, found) in required.iter().zip(found) {
        if !found {
            return Err(format!("missing external function definition of {owner}"));
        }
    }
    if marker.is_some() && !found_marker {
        return Err("missing types source marker".into());
    }
    Ok(())
}
