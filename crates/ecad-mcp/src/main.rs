//! `ecad-mcp`: MCP-Server über stdio. Die Arbeit macht `ecad_mcp::Server`.
//!
//! Aufruf: `ecad-mcp [--ordner <pfad>]`
//! Mit `--ordner` darf der Server nur Dateien in diesem Ordner anfassen.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use ecad_mcp::{Server, pfade::Pfade};

const HILFE: &str = "\
ecad-mcp: MCP-Server für JojoTechLab CAD (für Claude Desktop / Claude Code)

  ecad-mcp                  alle Pfade erlaubt
  ecad-mcp --ordner <pfad>  nur Dateien in diesem Ordner (empfohlen)
  ecad-mcp --version | --help

Der Server liest JSON-RPC von stdin und schreibt nach stdout.
Einrichten: siehe crates/ecad-mcp/README.md
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pfade = match argumente(&args) {
        Ok(Some(p)) => p,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ecad-mcp: {e}\n\n{HILFE}");
            return ExitCode::from(2);
        }
    };
    let server = Server::neu(pfade);
    eprintln!("ecad-mcp {} bereit", ecad_core::VERSION);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for zeile in stdin.lock().lines() {
        let Ok(zeile) = zeile else { break };
        if let Some(antwort) = server.bearbeiten(&zeile) {
            // Jede Antwort = eine Zeile, sofort abschicken
            if writeln!(stdout, "{antwort}")
                .and_then(|_| stdout.flush())
                .is_err()
            {
                break;
            }
        }
    }
    ExitCode::SUCCESS
}

/// Argumente lesen. `Ok(None)` = Hilfe/Version gezeigt, beenden.
fn argumente(args: &[String]) -> Result<Option<Pfade>, String> {
    let mut pfade = Pfade::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print!("{HILFE}");
                return Ok(None);
            }
            "--version" | "-V" => {
                println!("ecad-mcp {}", ecad_core::VERSION);
                return Ok(None);
            }
            "--ordner" => {
                let o = args.get(i + 1).ok_or("--ordner: Pfad fehlt")?;
                let o = Path::new(o);
                if !o.is_dir() {
                    return Err(format!("--ordner: {} ist kein Ordner", o.display()));
                }
                pfade = Pfade::mit_ordner(o);
                i += 1;
            }
            andere => return Err(format!("unbekannte Angabe: {andere}")),
        }
        i += 1;
    }
    Ok(Some(pfade))
}
