#![warn(unsafe_code)]

mod shell;

#[cfg(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86", target_arch = "arm", target_arch = "riscv64")
    )
))]
#[expect(
    unsafe_code,
    reason = "ignore SIGXFSZ at process startup so RLIMIT_FSIZE returns EFBIG instead of terminating with signal 25"
)]
fn ignore_sigxfsz() {
    const SIGXFSZ: i32 = 25;
    const SIG_IGN: usize = 1;
    unsafe extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    // SAFETY: Setting SIGXFSZ disposition to SIG_IGN before spawning threads is async-signal-safe and mirrors Rust std's SIGPIPE handling.
    let _ = unsafe { signal(SIGXFSZ, SIG_IGN) };
}

#[cfg(not(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86", target_arch = "arm", target_arch = "riscv64")
    )
)))]
fn ignore_sigxfsz() {}

fn main() -> std::process::ExitCode {
    ignore_sigxfsz();
    match shell::run(std::env::args_os().skip(1)) {
        Ok(code) => code.into(),
        Err(err) => {
            eprintln!("scalens-v2: {err}");
            2.into()
        }
    }
}
