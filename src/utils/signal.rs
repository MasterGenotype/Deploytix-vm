//! Signal handling utilities

use std::sync::atomic::{AtomicBool, Ordering};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Install signal handlers for graceful shutdown
pub fn install_signal_handlers() {
    unsafe {
        libc::signal(libc::SIGINT, handler_addr());
        libc::signal(libc::SIGTERM, handler_addr());
    }
}

fn handler_addr() -> libc::sighandler_t {
    signal_handler as extern "C" fn(libc::c_int) as libc::sighandler_t
}

extern "C" fn signal_handler(_sig: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Check if an interrupt signal has been received
pub fn is_interrupted() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}
