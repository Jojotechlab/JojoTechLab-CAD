//! Prüft den Schalter „MCP an/aus“ aus dem Editor (siehe `ecad_format::mcp_sperre`).

use std::path::Path;

/// Fehler, wenn der Plan im Editor für den MCP ausgeschaltet ist.
pub fn pruefen(plan: &str) -> Result<(), String> {
    if ecad_format::mcp_sperre::ist_aus(Path::new(plan)) {
        Err(format!(
            "{plan}: MCP ist im Editor ausgeschaltet. Nur Lesen geht. \
             Einschalten: im Editor unten „MCP: aus“ anklicken."
        ))
    } else {
        Ok(())
    }
}
