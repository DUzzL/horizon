//! The signals an attached CLI gets while it owns a child, and the exit codes it passes on.
use std::{
    io,
    process::ExitStatus,
    sync::atomic::{AtomicU32, Ordering},
};
static PENDING: AtomicU32 = AtomicU32::new(0);
const SIGNALS: [i32; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];
extern "C" fn record(signal: i32) {
    if let Some(index) = SIGNALS.iter().position(|&value| value == signal) {
        PENDING.fetch_or(1 << index, Ordering::SeqCst);
    }
}

/// One per attached CLI/holder process. Install before spawn, before other signal consumers.
pub struct Forward(Vec<(i32, libc::sigaction)>);
impl Forward {
    /// Preserve prior actions and restore partial installation on failure.
    pub fn install() -> io::Result<Self> {
        PENDING.store(0, Ordering::SeqCst);
        let mut guard = Self(Vec::new());
        for signal in SIGNALS {
            // SAFETY: zero is valid sigaction storage; only the atomic handler runs on signals.
            let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
            action.sa_sigaction = record as *const () as usize;
            action.sa_flags = libc::SA_RESTART;
            let mut previous = std::mem::MaybeUninit::uninit();
            unsafe {
                libc::sigemptyset(&mut action.sa_mask);
                if libc::sigaction(signal, &action, previous.as_mut_ptr()) != 0 {
                    return Err(io::Error::last_os_error());
                }
                guard.0.push((signal, previous.assume_init()));
            }
        }
        Ok(guard)
    }
    /// A preparation handles the signal as cancellation of its whole process tree.
    pub(crate) fn pending(&self) -> Option<i32> {
        let pending = PENDING.load(Ordering::SeqCst);
        SIGNALS.get(pending.trailing_zeros() as usize).copied()
    }

    /// Stop intercepting before the last read: a signal caught after the last
    /// child poll must still determine the CLI's exit code.
    pub(crate) fn finish(mut self) -> Option<i32> {
        self.restore();
        self.pending()
    }
}
/// Preserve ordinary codes and the conventional 128 + signal for Unix termination.
pub fn exit_code(status: ExitStatus) -> io::Result<i32> {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests;

impl Forward {
    fn restore(&mut self) {
        for (signal, previous) in self.0.drain(..).rev() {
            // SAFETY: these exact prior actions were returned by successful sigaction calls.
            unsafe {
                libc::sigaction(signal, &previous, std::ptr::null_mut());
            }
        }
    }
}

impl Drop for Forward {
    fn drop(&mut self) {
        self.restore();
    }
}
