//! A single caller-authorized source file, not an account/store authority.
use super::{checked_file, fixed_ntfs, identify, local_syntax, physical_path, HeldDir};
use sha2::{Digest, Sha256};
use std::{io::{self, Read}, path::{Path, PathBuf}};

pub(crate) fn read(path: &Path, sha256: &str, limit: usize) -> io::Result<String> {
    let deny = || super::invalid("expected an exact held ordinary local .wang file and matching lowercase SHA-256");
    let mut digest = [0u8; 32];
    if sha256.len() != 64
        || !sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || hex::decode_to_slice(sha256, &mut digest).is_err()
    { return Err(deny()); }
    let raw = path.to_str().ok_or_else(deny)?;
    let bytes = raw.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_uppercase() || &bytes[1..3] != b":\\"
        || !raw[3..].split('\\').all(|name| !name.is_empty()
            && !name.ends_with('.') && !name.ends_with(' ')
            && !name.chars().any(|c| c.is_control() || "/:<>\"|?*".contains(c)))
        || path.extension().and_then(|ext| ext.to_str()) != Some("wang")
    { return Err(deny()); }
    local_syntax(path).map_err(|_| deny())?;
    let exact = PathBuf::from(format!(r"\\?\{raw}"));
    let mut chain: Vec<_> = exact.ancestors().skip(1).filter(|p| p.is_absolute()).take(34).collect();
    if chain.is_empty() || chain.len() > 33 { return Err(deny()); }
    chain.reverse();
    let head = HeldDir::open(chain[0].to_owned()).map_err(|_| deny())?;
    fixed_ntfs(&head.file).map_err(|_| deny())?;
    // SUBST or a mounted alternate root cannot supply the bare volume handle.
    if physical_path(&head.file).map_err(|_| deny())?.components().count() != 2 { return Err(deny()); }
    let mut held = vec![head];
    for path in &chain[1..] {
        let parent = held.last().ok_or_else(deny)?;
        let name = path.file_name().ok_or_else(deny)?;
        let next = HeldDir::open(path.to_path_buf()).map_err(|_| deny())?;
        if next.id.volume != parent.id.volume || next.id == parent.id
            || physical_path(&next.file).map_err(|_| deny())?
                != physical_path(&parent.file).map_err(|_| deny())?.join(name)
        { return Err(deny()); }
        held.push(next);
    }
    let parent = held.last().ok_or_else(deny)?;
    let name = exact.file_name().ok_or_else(deny)?;
    let (mut file, id) = checked_file(&exact, parent.id.volume).map_err(|_| deny())?;
    let full = physical_path(&parent.file).map_err(|_| deny())?.join(name);
    if id == parent.id || physical_path(&file).map_err(|_| deny())? != full { return Err(deny()); }
    let len = file.metadata().map_err(|_| deny())?.len();
    if len == 0 || len > limit as u64 { return Err(deny()); }
    let mut source = Vec::with_capacity(len as usize);
    (&mut file).take(len + 1).read_to_end(&mut source).map_err(|_| deny())?;
    if source.len() as u64 != len || <[u8; 32]>::from(Sha256::digest(&source)) != digest
        || identify(&file, false).map_err(|_| deny())? != id
        || physical_path(&file).map_err(|_| deny())? != full
    { return Err(deny()); }
    for dir in &held { dir.check().map_err(|_| deny())?; }
    String::from_utf8(source).map_err(|_| deny())
}
