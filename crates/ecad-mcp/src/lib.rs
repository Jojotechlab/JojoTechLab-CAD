//! MCP-Server für JojoTechLab CAD.
//!
//! MCP (Model Context Protocol) = Sprache, mit der Claude Desktop oder
//! Claude Code Werkzeuge aufrufen. Ablauf über stdio:
//!
//! ```text
//! Claude ──JSON-Zeile──▶ stdin ─▶ Server::bearbeiten ─▶ werkzeuge ─▶ ecad_cli
//! Claude ◀─JSON-Zeile── stdout ◀──────────────┘
//! ```
//!
//! Jede Nachricht ist eine Zeile JSON-RPC 2.0. Meldungen für Menschen
//! gehen nach stderr, damit stdout sauber bleibt.

pub mod bibliothek;
pub mod bild;
pub mod datei;
pub mod katalog;
pub mod lesen;
pub mod pfade;
pub mod sperre;
pub mod stapel;
pub mod werkzeuge;
pub mod zeichnen;

use serde_json::{Value, json};

use pfade::Pfade;

/// MCP-Versionen, die der Server kennt (neueste zuerst).
pub const VERSIONEN: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// JSON-RPC Fehlernummern.
const PARSE_FEHLER: i64 = -32700;
const UNGUELTIG: i64 = -32600;
const UNBEKANNT: i64 = -32601;
const FALSCHE_PARAMETER: i64 = -32602;

/// Hinweis für Claude, wie der Server gedacht ist.
const ANLEITUNG: &str = "JojoTechLab-CAD-Pläne sind JSON-Dateien. Start: befehle_finden. \
Ansehen: plan_ansehen. Ändern: befehl_ausfuehren (erst mit probe=true) oder stapel \
(mehrere Änderungen, alle oder keine) oder plan_datei_lesen + plan_datei_schreiben. \
Zeichnen: symbole_finden, blatt_lesen, dann plan_bearbeiten (Bauteile setzen, \
Leitungen ziehen). Nach jeder Änderung plan_ansehen aufrufen. Meldet ein Werkzeug \
\"MCP ist im Editor ausgeschaltet\", nichts ändern und den Nutzer fragen. \
Sicherheit: Die Prüfung ist nur eine Hilfe, Anlagen und Schaltschränke muss immer \
eine Elektrofachkraft prüfen.";

/// Der Server. Hat keinen Zustand außer der Pfad-Regel.
#[derive(Debug, Default)]
pub struct Server {
    pub pfade: Pfade,
}

impl Server {
    pub fn neu(pfade: Pfade) -> Server {
        Server { pfade }
    }

    /// Eine Zeile von Claude bearbeiten. Antwort-Zeile oder `None`
    /// (bei Benachrichtigungen ohne `id` wird nicht geantwortet).
    pub fn bearbeiten(&self, zeile: &str) -> Option<String> {
        let zeile = zeile.trim();
        if zeile.is_empty() {
            return None;
        }
        let nachricht: Value = match serde_json::from_str(zeile) {
            Ok(v) => v,
            Err(e) => {
                return Some(fehler(
                    Value::Null,
                    PARSE_FEHLER,
                    &format!("Kein JSON: {e}"),
                ));
            }
        };
        let Some(obj) = nachricht.as_object() else {
            return Some(fehler(
                Value::Null,
                UNGUELTIG,
                "Nachricht muss ein Objekt sein",
            ));
        };
        let id = obj.get("id").cloned();
        let methode = obj.get("method").and_then(Value::as_str);
        let params = obj.get("params").cloned().unwrap_or(Value::Null);
        match (id, methode) {
            // Benachrichtigung (z. B. notifications/initialized): still annehmen
            (None, _) => None,
            // Antwort von Claude auf eine Frage von uns: stellen wir nicht, also ignorieren
            (Some(_), None) if obj.contains_key("result") || obj.contains_key("error") => None,
            (Some(id), None) => Some(fehler(id, UNGUELTIG, "\"method\" fehlt")),
            (Some(id), Some(m)) => Some(match self.methode(m, &params) {
                Ok(ergebnis) => antwort(id, ergebnis),
                Err((code, text)) => fehler(id, code, &text),
            }),
        }
    }

    fn methode(&self, methode: &str, params: &Value) -> Result<Value, (i64, String)> {
        match methode {
            "initialize" => Ok(begruessung(params)),
            "server/discover" => Ok(entdecken()),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": werkzeuge::liste() })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or((FALSCHE_PARAMETER, "tools/call: \"name\" fehlt".to_string()))?;
                let leer = json!({});
                let args = params.get("arguments").unwrap_or(&leer);
                if !werkzeuge::gibt_es(name) {
                    return Err((
                        FALSCHE_PARAMETER,
                        format!("Werkzeug \"{name}\" gibt es nicht"),
                    ));
                }
                let e = werkzeuge::aufrufen(name, args, &self.pfade);
                let mut inhalt = vec![json!({ "type": "text", "text": e.text })];
                if let Some(png) = &e.bild {
                    inhalt.insert(
                        0,
                        json!({"type": "image", "mimeType": "image/png", "data": bild::base64(png)}),
                    );
                }
                Ok(json!({ "content": inhalt, "isError": e.fehler }))
            }
            _ => Err((UNBEKANNT, format!("Methode \"{methode}\" gibt es nicht"))),
        }
    }
}

/// Wer wir sind und was wir können.
fn server_info() -> Value {
    json!({
        "name": "jojotechlab-cad",
        "title": "JojoTechLab CAD",
        "version": ecad_core::VERSION
    })
}

fn faehigkeiten() -> Value {
    json!({ "tools": { "listChanged": false } })
}

/// Antwort auf `initialize`: Version aushandeln.
/// Kennen wir Claudes Version, nehmen wir sie, sonst unsere neueste.
fn begruessung(params: &Value) -> Value {
    let gewuenscht = params.get("protocolVersion").and_then(Value::as_str);
    let version = match gewuenscht {
        Some(v) if VERSIONEN.contains(&v) => v,
        _ => VERSIONEN[0],
    };
    json!({
        "protocolVersion": version,
        "capabilities": faehigkeiten(),
        "serverInfo": server_info(),
        "instructions": ANLEITUNG
    })
}

/// Antwort auf `server/discover` (neue MCP-Fassung ohne Handschlag).
fn entdecken() -> Value {
    json!({
        "supportedVersions": VERSIONEN,
        "capabilities": faehigkeiten(),
        "serverInfo": server_info(),
        "instructions": ANLEITUNG
    })
}

fn antwort(id: Value, ergebnis: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": ergebnis }).to_string()
}

fn fehler(id: Value, code: i64, text: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": text } }).to_string()
}

#[cfg(test)]
mod tests;
