//! Signal handling utilities

use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
use std::sync::atomic::{AtomicBool, Ordering};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Install signal handlers for graceful shutdown using sigaction (POSIX-correct)
pub fn install_signal_handlers() {
    let action = SigAction::new(
        SigHandler::Handler(signal_handler),
        // SA_RESTART: auto-restart interrupted syscalls rather than returning EINTR
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // Safety: signal_handler only writes an atomic bool, which is async-signal-safe
    unsafe {
        sigaction(Signal::SIGINT, &action).expect("sigaction SIGINT failed");
        sigaction(Signal::SIGTERM, &action).expect("sigaction SIGTERM failed");
    }
}

extern "C" fn signal_handler(_sig: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Check if an interrupt signal has been received
pub fn is_interrupted() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}
