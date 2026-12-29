use super::*;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;

static PREVIOUS: AtomicU32 = AtomicU32::new(0);
extern "C" fn previous(_: i32) {
    PREVIOUS.fetch_add(1, Ordering::SeqCst);
}
fn raise(signal: i32) {
    // SAFETY: this process handles all of SIGNALS.
    assert_eq!(unsafe { libc::raise(signal) }, 0);
}

/// Signal actions belong to the whole process, so this runs in one of its own.
#[test]
fn a_dropped_forward_restores_the_prior_actions() {
    if std::env::var_os("HORIZON_SIGNAL_RESTORE").is_none() {
        assert!(Command::new(std::env::current_exe().unwrap())
            .args([
                "--include-ignored",
                "--exact",
                "process::supervisor::tests::a_dropped_forward_restores_the_prior_actions",
            ])
            .env("HORIZON_SIGNAL_RESTORE", "1")
            .status()
            .unwrap()
            .success());
        return;
    }
    for signal in SIGNALS {
        // SAFETY: the handler only touches an atomic.
        unsafe {
            libc::signal(signal, previous as *const () as usize);
        }
    }
    let forward = Forward::install().unwrap();
    raise(libc::SIGTERM);
    assert_eq!(forward.pending(), Some(libc::SIGTERM));
    assert_eq!(PREVIOUS.load(Ordering::SeqCst), 0);
    drop(forward);
    for signal in SIGNALS {
        raise(signal);
    }
    assert_eq!(PREVIOUS.load(Ordering::SeqCst), 3);
}

#[test]
fn exit_codes_are_kept_and_a_signal_becomes_128_plus_its_number() {
    let code = |raw| exit_code(ExitStatus::from_raw(raw)).unwrap();
    assert_eq!(code(37 << 8), 37);
    assert_eq!(code(libc::SIGINT), 130);
    assert_eq!(code(libc::SIGTERM), 143);
}
