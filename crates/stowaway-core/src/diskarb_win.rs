//! Eject guard on Windows: nothing to register. Windows itself refuses "Safely Remove Hardware" while any
//! program has a file open on the drive, which is exactly when a moved folder is in use.

use std::path::Path;

pub type Policy = dyn Fn(&Path) -> Option<String> + Send + Sync;

/// Kept for the same call sites as on macOS; the policy is never asked.
pub struct EjectGuard;

impl EjectGuard {
    pub fn start(_policy: Box<Policy>) -> EjectGuard {
        EjectGuard
    }
}
