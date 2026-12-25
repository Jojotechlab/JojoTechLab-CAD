//! Das fertige Programm über stdin/stdout testen, so wie Claude es startet.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn gespraech_ueber_stdio() {
    let o = std::env::temp_dir().join(format!("ecad-mcp-stdio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).unwrap();
    let mut kind = Command::new(env!("CARGO_BIN_EXE_ecad-mcp"))
        .arg("--ordner")
        .arg(&o)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let eingabe = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"befehl_ausfuehren","arguments":{"befehl":"neu","datei":"p.json"}}}"#,
    ];
    {
        let mut ein = kind.stdin.take().unwrap();
        for z in eingabe {
            writeln!(ein, "{z}").unwrap();
        }
    } // stdin zu = Server beendet sich
    let aus = kind.wait_with_output().unwrap();
    assert!(aus.status.success());
    let text = String::from_utf8(aus.stdout).unwrap();
    let zeilen: Vec<serde_json::Value> = text
        .lines()
        .map(|z| serde_json::from_str(z).unwrap())
        .collect();
    // 3 Anfragen mit id, 1 Benachrichtigung ohne Antwort
    assert_eq!(zeilen.len(), 3, "{text}");
    assert_eq!(zeilen[0]["result"]["protocolVersion"], "2025-06-18");
    assert!(zeilen[1]["result"]["tools"].is_array());
    assert_eq!(zeilen[2]["result"]["isError"], false, "{text}");
    assert!(o.join("p.json").exists());
}
