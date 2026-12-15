//! Opt-in interpreter services for Rust hosts such as a local game worker.
//! The Rust caller owns the input, request threads and virtual clock. This
//! path does not use the archive watcher, C ABI, or an ambient StdHost.

pub use wang_core::interp::verified::{
    Generation, PreparedRequestSource, RequestRetirement, Scalar, TrustedSnapshot,
    VerifiedRequest, VerifiedRequestService,
};
use wang_core::Diagnostic;

/// Open the first checked generation of a stateless Rust request service.
/// An admitted request owns its generation independently of future commits.
pub fn open_verified_request_service(source: TrustedSnapshot) -> Result<VerifiedRequestService, Vec<Diagnostic>> {
    VerifiedRequestService::open(source)
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests;
