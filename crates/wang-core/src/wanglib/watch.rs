//! Shared content observation for archive watchers, not a package admission policy.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::interp::{PendingReload, ReloadSlot};

use super::{check_decoded_header, open_bytes_for_consumer, read_header, ArchiveConsumer, LibPackage};

type Fingerprint = [u8; 32];

struct PollArchiveError {
    message: String,
    // Set only if a complete supported envelope parsed from the exact bytes.
    complete_rejected_image: Option<Fingerprint>,
}

/// One checked archive and the fingerprint of exactly the image decoded.
#[doc(hidden)]
pub struct ObservedArchive {
    package: LibPackage,
    fingerprint: Fingerprint,
}

impl ObservedArchive {
    pub fn package(&self) -> &LibPackage {
        &self.package
    }

    pub(crate) fn into_program(self) -> (std::sync::Arc<crate::checker::CheckedProject>, Fingerprint) {
        (self.package.program, self.fingerprint)
    }
}

/// A native-plugin checked packet for the public C host. Its program and
/// baked policy travel together; it does not carry owned worker authority.
#[doc(hidden)]
pub struct HostedArchive(pub(crate) LibPackage);

impl HostedArchive {
    pub fn package(&self) -> &LibPackage {
        &self.0
    }
}

/// An archive observer; the last observed image is not a VM commit receipt.
pub struct ArchiveWatch {
    consumer: ArchiveConsumer,
    observed: Fingerprint,
    read_error: Option<io::ErrorKind>,
}

impl ArchiveWatch {
    /// Record the bytes actually checked at startup, not a later disk sample.
    pub fn open(path: &Path) -> Result<(LibPackage, Self), String> {
        Self::open_for_consumer(path, ArchiveConsumer::Interpreter)
    }

    /// Check with the same consumer at startup and on subsequent polls.
    pub fn open_for_consumer(
        path: &Path,
        consumer: ArchiveConsumer,
    ) -> Result<(LibPackage, Self), String> {
        let (first, watcher) = Self::open_observed_for_consumer(path, consumer)?;
        Ok((first.package, watcher))
    }

    /// Open the public C host's initial archive using the existing native
    /// plugin consumer; keep the policy attached for ordinary VM loading.
    #[doc(hidden)]
    pub fn open_hosted_native(path: &Path, watch: bool) -> Result<(HostedArchive, Option<Self>), String> {
        let consumer = ArchiveConsumer::NativePlugin;
        if watch {
            let (package, observer) = Self::open_for_consumer(path, consumer)?;
            Ok((HostedArchive(package), Some(observer)))
        } else {
            let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
            let package = open_bytes_for_consumer(&bytes, consumer)?;
            Ok((HostedArchive(package), None))
        }
    }

    /// Public C host replacement, with the same existing file observation
    /// semantics and native-plugin consumer as startup.
    #[doc(hidden)]
    pub fn poll_hosted_native_until_stopped(
        &mut self,
        path: &Path,
        stopped: impl FnMut() -> bool,
    ) -> Result<Option<HostedArchive>, String> {
        if self.consumer != ArchiveConsumer::NativePlugin {
            return Err("hosted native archive reload requires a NativePlugin observer".into());
        }
        self.poll_until_stopped(path, stopped).map(|next| next.map(HostedArchive))
    }

    /// Open the first interpreter archive together with its sealed observation.
    #[doc(hidden)]
    pub fn open_observed(path: &Path) -> Result<(ObservedArchive, Self), String> {
        Self::open_observed_for_consumer(path, ArchiveConsumer::Interpreter)
    }

    /// Pin the first exact archive observation for the explicit Rust owner.
    #[doc(hidden)]
    pub fn open_owned_native(path: &Path) -> Result<(ObservedArchive, Self), String> {
        Self::open_observed_for_consumer(path, ArchiveConsumer::NativePlugin)
    }

    fn open_observed_for_consumer(
        path: &Path,
        consumer: ArchiveConsumer,
    ) -> Result<(ObservedArchive, Self), String> {
        let bytes = fs::read(path).map_err(|error| read_diagnostic(path, consumer, error))?;
        let package = decode(path, consumer, &bytes)?;
        let fingerprint = Sha256::digest(&bytes).into();
        Ok((ObservedArchive { package, fingerprint },
            Self { consumer, observed: fingerprint, read_error: None }))
    }

    /// Observe one poll, without rechecking or publishing identical images.
    pub fn poll(&mut self, path: &Path) -> Result<Option<LibPackage>, String> {
        self.poll_until_stopped(path, || false)
    }

    /// Cooperatively stop between reads. Does not interrupt OS I/O or checking.
    pub fn poll_until_stopped(
        &mut self,
        path: &Path,
        stopped: impl FnMut() -> bool,
    ) -> Result<Option<LibPackage>, String> {
        self.poll_observed_until_stopped(path, stopped)
            .map(|result| result.map(|archive| archive.package))
            .map_err(|error| error.message)
    }

    /// Observe changed bytes with the exact decoded image's identity.
    #[doc(hidden)]
    pub fn poll_observed(&mut self, path: &Path) -> Result<Option<ObservedArchive>, String> {
        self.poll_observed_until_stopped(path, || false)
            .map_err(|error| error.message)
    }

    /// Deliver a digest-bearing checked observation to the Rust owner only.
    #[doc(hidden)]
    pub fn poll_owned_native_until_stopped(
        &mut self,
        path: &Path,
        stopped: impl FnMut() -> bool,
    ) -> Result<Option<ObservedArchive>, String> {
        if self.consumer != ArchiveConsumer::NativePlugin {
            return Err("owned native archive reload requires a NativePlugin observer".into());
        }
        self.poll_observed_until_stopped(path, stopped).map_err(|error| error.message)
    }

    /// Poll and update the explicit Rust owner's single-producer mailbox.
    /// The returned line describes a queued offer, not an installation.
    #[doc(hidden)]
    pub fn poll_owned_native_reload_until_stopped(
        &mut self,
        path: &Path,
        slot: &ReloadSlot,
        mut stopped: impl FnMut() -> bool,
        notice: impl FnOnce(&LibPackage) -> String,
    ) -> Result<Option<String>, String> {
        if self.consumer != ArchiveConsumer::NativePlugin {
            return Err("owned native archive reload requires a NativePlugin observer".into());
        }
        let observation = self.poll_observed_until_stopped(path, &mut stopped);
        if stopped() {
            return Ok(None);
        }
        match observation {
            Ok(Some(archive)) => {
                let line = notice(archive.package());
                Ok(PendingReload::offer_owned_archive(slot, archive).then_some(line))
            }
            Ok(None) => Ok(None),
            Err(error) => {
                if let Some(image) = error.complete_rejected_image {
                    PendingReload::withdraw_archive_offer(slot, image);
                }
                Err(error.message)
            }
        }
    }

    /// Poll and update the CLI interpreter's single-producer reload mailbox.
    /// A true result means an offer was queued, not installed.
    #[doc(hidden)]
    pub fn poll_cli_reload(
        &mut self,
        path: &Path,
        slot: &ReloadSlot,
        notice: impl FnOnce(&LibPackage) -> String,
    ) -> Result<bool, String> {
        if self.consumer != ArchiveConsumer::Interpreter {
            return Err("CLI archive reload requires an interpreter observer".into());
        }
        match self.poll_observed_until_stopped(path, || false) {
            Ok(Some(archive)) => {
                let notice = notice(archive.package());
                Ok(PendingReload::offer_cli_archive(slot, archive, notice))
            }
            Ok(None) => Ok(false),
            Err(error) => {
                if let Some(image) = error.complete_rejected_image {
                    PendingReload::withdraw_archive_offer(slot, image);
                }
                Err(error.message)
            }
        }
    }

    fn poll_observed_until_stopped(
        &mut self,
        path: &Path,
        mut stopped: impl FnMut() -> bool,
    ) -> Result<Option<ObservedArchive>, PollArchiveError> {
        let image = match self.read_changed(path, &mut stopped) {
            Ok(image) => {
                self.read_error = None;
                image
            }
            Err(error) => {
                let kind = error.kind();
                let previous = self.read_error.replace(kind);
                if kind == io::ErrorKind::NotFound || previous == Some(kind) {
                    return Ok(None);
                }
                return Err(PollArchiveError {
                    message: read_diagnostic(path, self.consumer, error),
                    complete_rejected_image: None,
                });
            }
        };
        let Some((fingerprint, bytes)) = image else {
            return Ok(None);
        };
        if stopped() {
            return Ok(None);
        }
        // A checked or rejected image is still the image observed. An
        // unavailable file never replaces this observation.
        self.observed = fingerprint;
        // EOF alone does not distinguish a complete image from an unfinished
        // save. Only the existing strict envelope parser makes that distinction.
        let failure = |message, complete_rejected_image| PollArchiveError {
            message: decode_diagnostic(path, self.consumer, message),
            complete_rejected_image,
        };
        let header = read_header(&bytes).map_err(|error| failure(error, None))?;
        check_decoded_header(header, self.consumer)
            .map(|package| Some(ObservedArchive { package, fingerprint }))
            .map_err(|error| failure(error, Some(fingerprint)))
    }

    fn read_changed(
        &self,
        path: &Path,
        stopped: &mut impl FnMut() -> bool,
    ) -> io::Result<Option<(Fingerprint, Vec<u8>)>> {
        if stopped() {
            return Ok(None);
        }
        if !fs::metadata(path)?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular archive file"));
        }
        read_changed_image(&mut File::open(path)?, self.observed, stopped)
    }
}

fn read_diagnostic(path: &Path, consumer: ArchiveConsumer, error: io::Error) -> String {
    if consumer == ArchiveConsumer::NativePlugin {
        format!("{}: {error}", path.display())
    } else {
        format!("cannot read {}: {error}", path.display())
    }
}

fn decode(path: &Path, consumer: ArchiveConsumer, bytes: &[u8]) -> Result<LibPackage, String> {
    open_bytes_for_consumer(bytes, consumer).map_err(|error| decode_diagnostic(path, consumer, error))
}

fn decode_diagnostic(path: &Path, consumer: ArchiveConsumer, error: String) -> String {
    if consumer == ArchiveConsumer::NativePlugin {
        error
    } else {
        format!("{}: {error}", path.display())
    }
}

fn visit_chunks(
    file: &mut impl Read,
    stopped: &mut impl FnMut() -> bool,
    mut visit: impl FnMut(&[u8]),
) -> io::Result<bool> {
    let mut chunk = [0; 8192];
    while !stopped() {
        let count = match file.read(&mut chunk) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            return Ok(true);
        }
        visit(&chunk[..count]);
    }
    Ok(false)
}

fn read_changed_image(
    file: &mut (impl Read + Seek),
    observed: Fingerprint,
    stopped: &mut impl FnMut() -> bool,
) -> io::Result<Option<(Fingerprint, Vec<u8>)>> {
    let mut hash = Sha256::new();
    if !visit_chunks(file, stopped, |chunk| hash.update(chunk))?
        || Fingerprint::from(hash.finalize()) == observed
        || stopped()
    {
        return Ok(None);
    }

    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    let mut hash = Sha256::new();
    if !visit_chunks(file, stopped, |chunk| {
        hash.update(chunk);
        bytes.extend_from_slice(chunk);
    })? {
        return Ok(None);
    }
    // An in-place writer can change the opened file after sampling. The
    // immutable bytes that will actually be decoded determine the identity.
    let fingerprint = hash.finalize().into();
    Ok((fingerprint != observed).then_some((fingerprint, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct ChangedAtRewind(Cursor<&'static [u8]>, &'static [u8]);

    impl Read for ChangedAtRewind {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.0.read(buffer)
        }
    }

    impl Seek for ChangedAtRewind {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
            self.0 = Cursor::new(self.1);
            self.0.seek(position)
        }
    }

    #[test]
    fn identity_is_of_the_bytes_passed_to_the_decoder() {
        let old = Sha256::digest(b"current").into();
        let mut same = ChangedAtRewind(Cursor::new(b"sampled"), b"current");
        assert!(read_changed_image(&mut same, old, &mut || false).unwrap().is_none());

        let mut different = ChangedAtRewind(Cursor::new(b"sampled"), b"later");
        let (digest, bytes) = read_changed_image(&mut different, old, &mut || false).unwrap().unwrap();
        assert_eq!(bytes, b"later");
        assert_eq!(digest, Fingerprint::from(Sha256::digest(b"later")));
    }

    #[test]
    fn stopping_during_either_pass_discards_the_unfinished_observation() {
        let old = Sha256::digest(b"current").into();
        let data = [b'x'; 16_384];
        let mut first_pass = Cursor::new(data);
        let mut polls = 0;
        let result = read_changed_image(&mut first_pass, old, &mut || {
            polls += 1;
            polls == 2
        });
        assert!(result.unwrap().is_none());
        assert_eq!(first_pass.position(), 8192);

        let mut second_pass = ChangedAtRewind(Cursor::new(b"sampled"), b"later");
        let mut polls = 0;
        let result = read_changed_image(&mut second_pass, old, &mut || {
            polls += 1;
            polls == 5
        });
        assert!(result.unwrap().is_none());
        assert_eq!(second_pass.0.position(), b"later".len() as u64);
    }

    #[test]
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn desktop_plugin_observer_uses_the_native_archive_target() {
        let header = serde_json::json!({
            "format": "wanglib/1", "abi": super::super::ABI_VERSION,
            "name": "example", "version": "1", "target": "app", "entry": "main.wang",
            "files": [{"name": "main.wang", "source": "fn main() {}"}],
        });
        let mut image = b"WANGLIB\x01".to_vec();
        image.extend(serde_json::to_vec(&header).unwrap());
        let path = Path::new("example.wanglib");
        assert_eq!(decode(path, ArchiveConsumer::Interpreter, &image).unwrap().target, "app");
        assert_eq!(
            decode(path, ArchiveConsumer::NativePlugin, &image).err().unwrap(),
            "E_ARCHIVE_TARGET: expected server, found app",
        );
    }
}
