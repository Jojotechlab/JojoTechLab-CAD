//! Kommandozeile `ecad`. Die Arbeit macht `ecad_cli::ausfuehren`.

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let aus = ecad_cli::ausfuehren(&args);
    if aus.code == ecad_cli::CODE_AUFRUF {
        let _ = std::io::stderr().write_all(aus.text.as_bytes());
    } else {
        let _ = std::io::stdout().write_all(aus.text.as_bytes());
    }
    ExitCode::from(aus.code)
}
