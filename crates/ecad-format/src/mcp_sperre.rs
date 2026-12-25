//! Schalter „MCP an/aus“ für einen Plan.
//!
//! Aus = neben dem Plan liegt die Datei `<plan>.json.mcp-aus`. Dann ändert
//! der MCP-Server (Claude) den Plan nicht, und der Editor lädt nichts neu.
//! Eine Datei statt einer Einstellung: so sehen es Editor und MCP-Server,
//! auch als getrennte Programme, auf Windows, Linux und macOS.

use std::path::{Path, PathBuf};

/// Endung der Sperr-Datei.
pub const ENDUNG: &str = ".mcp-aus";

/// Pfad der Sperr-Datei zu einem Plan.
pub fn sperr_datei(plan: &Path) -> PathBuf {
    let mut s = plan.as_os_str().to_os_string();
    s.push(ENDUNG);
    PathBuf::from(s)
}

/// Ist der MCP für diesen Plan aus?
pub fn ist_aus(plan: &Path) -> bool {
    sperr_datei(plan).exists()
}

/// MCP für diesen Plan an- oder ausschalten.
pub fn setzen(plan: &Path, an: bool) -> std::io::Result<()> {
    let d = sperr_datei(plan);
    if an {
        match std::fs::remove_file(&d) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        std::fs::write(
            &d,
            "JojoTechLab CAD: MCP für diesen Plan ausgeschaltet. Datei löschen = wieder an.\n",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_und_aus() {
        let p = std::env::temp_dir().join(format!("ecad-sperre-{}.json", std::process::id()));
        assert!(!ist_aus(&p));
        setzen(&p, false).unwrap();
        assert!(ist_aus(&p));
        assert!(sperr_datei(&p).to_string_lossy().ends_with(".json.mcp-aus"));
        setzen(&p, true).unwrap();
        assert!(!ist_aus(&p));
        // zweimal an: kein Fehler
        setzen(&p, true).unwrap();
    }
}
