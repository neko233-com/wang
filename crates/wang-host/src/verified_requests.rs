//! Opt-in interpreter services for Rust hosts such as a local game worker.
//! The Rust caller owns the input, request threads and virtual clock. This
//! path does not use the archive watcher, C ABI, or an ambient StdHost.

pub use wang_core::interp::verified::{
    ConfigSlot, ConfiguredRequestService, Generation, PreparedConfiguredRequest,
    PreparedRequestSource, RequestRetirement, Scalar, TrustedSnapshot, VerifiedRequest,
    VerifiedRequestService,
};
use wang_core::Diagnostic;

/// Open the first checked generation of a stateless Rust request service.
/// An admitted request owns its generation independently of future commits.
pub fn open_verified_request_service(source: TrustedSnapshot) -> Result<VerifiedRequestService, Vec<Diagnostic>> {
    VerifiedRequestService::open(source)
}

/// Open one stable service with a separately checked, read-only WNGR1
/// configuration. Neither this role nor the ordinary entry shares a live VM.
pub fn open_configured_request_service(
    source: TrustedSnapshot,
    schema: TrustedSnapshot,
    record_id: &str,
    bytes: &[u8],
    slots: Vec<ConfigSlot>,
) -> Result<ConfiguredRequestService, Vec<Diagnostic>> {
    ConfiguredRequestService::open(source, schema, record_id, bytes, slots)
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests;
#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod configuration_tests;
