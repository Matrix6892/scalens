mod shell;

fn main() -> std::process::ExitCode {
    match shell::run(std::env::args().skip(1)) {
        Ok(code) => code.into(),
        Err(err) => {
            eprintln!("scalens-v2: {err}");
            2.into()
        }
    }
}
