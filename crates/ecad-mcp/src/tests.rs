//! Tests: ganze MCP-Gespräche Zeile für Zeile.

use super::*;
use std::path::PathBuf;

/// Eigener leerer Ordner je Test.
fn ordner(name: &str) -> PathBuf {
    let o = std::env::temp_dir().join(format!("ecad-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).unwrap();
    o
}

fn server(o: &std::path::Path) -> Server {
    Server::neu(Pfade::mit_ordner(o))
}

/// Anfrage schicken, Antwort als JSON.
fn frage(s: &Server, methode: &str, params: Value) -> Value {
    let z = json!({"jsonrpc": "2.0", "id": 7, "method": methode, "params": params}).to_string();
    serde_json::from_str(&s.bearbeiten(&z).expect("Antwort fehlt")).unwrap()
}

/// Werkzeug aufrufen: (Text, isError).
fn werkzeug(s: &Server, name: &str, args: Value) -> (String, bool) {
    let a = frage(s, "tools/call", json!({"name": name, "arguments": args}));
    let r = &a["result"];
    (
        r["content"][0]["text"].as_str().unwrap().to_string(),
        r["isError"].as_bool().unwrap(),
    )
}

#[test]
fn handschlag() {
    let s = Server::default();
    let a = frage(
        &s,
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
    );
    assert_eq!(a["id"], 7);
    assert_eq!(a["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(a["result"]["serverInfo"]["name"], "jojotechlab-cad");
    assert!(a["result"]["capabilities"]["tools"].is_object());
    // Unbekannte Version: unsere neueste
    let a = frage(&s, "initialize", json!({"protocolVersion": "1999-01-01"}));
    assert_eq!(a["result"]["protocolVersion"], VERSIONEN[0]);
    // Benachrichtigung: keine Antwort
    let n = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert_eq!(s.bearbeiten(n), None);
    assert_eq!(frage(&s, "ping", json!({}))["result"], json!({}));
    assert!(frage(&s, "server/discover", json!({}))["result"]["supportedVersions"].is_array());
}

#[test]
fn kaputte_nachrichten() {
    let s = Server::default();
    let a: Value = serde_json::from_str(&s.bearbeiten("{kaputt").unwrap()).unwrap();
    assert_eq!(a["error"]["code"], PARSE_FEHLER);
    assert_eq!(
        frage(&s, "gibtsnicht", json!({}))["error"]["code"],
        UNBEKANNT
    );
    let a = frage(&s, "tools/call", json!({"name": "gibtsnicht"}));
    assert_eq!(a["error"]["code"], FALSCHE_PARAMETER);
    assert_eq!(s.bearbeiten("   "), None);
}

#[test]
fn werkzeug_liste_vollstaendig() {
    let s = Server::default();
    let a = frage(&s, "tools/list", json!({}));
    let liste = a["result"]["tools"].as_array().unwrap();
    assert_eq!(liste.len(), werkzeuge::NAMEN.len());
    for w in liste {
        assert!(werkzeuge::gibt_es(w["name"].as_str().unwrap()));
        assert!(w["description"].is_string());
        assert_eq!(w["inputSchema"]["type"], "object");
    }
}

/// Ordner mit Beispielplan p.json.
fn mit_plan(name: &str) -> (Server, PathBuf) {
    let o = ordner(name);
    let s = server(&o);
    let (t, f) = werkzeug(
        &s,
        "befehl_ausfuehren",
        json!({"befehl": "neu", "datei": "p.json"}),
    );
    assert!(!f, "{t}");
    (s, o)
}

#[test]
fn befehle_finden() {
    let s = Server::default();
    let (t, f) = werkzeug(&s, "befehle_finden", json!({"suche": "kabel"}));
    assert!(!f);
    let l: Value = serde_json::from_str(&t).unwrap();
    assert!(
        l.as_array()
            .unwrap()
            .iter()
            .any(|b| b["befehl"] == "kabel-neu")
    );
    let (t, _) = werkzeug(&s, "befehle_finden", json!({}));
    assert!(t.contains("kennbuchstaben"));
}

#[test]
fn befehl_ausfuehren_lesen() {
    let (s, o) = mit_plan("lesen");
    assert!(o.join("p.json").exists());
    // zweites Mal: nicht überschreiben
    assert!(
        werkzeug(
            &s,
            "befehl_ausfuehren",
            json!({"befehl": "neu", "datei": "p.json"})
        )
        .1
    );
    let (t, f) = werkzeug(
        &s,
        "befehl_ausfuehren",
        json!({"befehl": "info", "datei": "p.json", "json": true}),
    );
    assert!(!f, "{t}");
    assert!(serde_json::from_str::<Value>(&t).is_ok(), "kein JSON: {t}");
    let (t, f) = werkzeug(
        &s,
        "befehl_ausfuehren",
        json!({"befehl": "csv", "datei": "p.json", "angaben": ["stueckliste"]}),
    );
    assert!(!f && t.contains(';'), "{t}");
    let (t, f) = werkzeug(&s, "befehl_ausfuehren", json!({"befehl": "kennbuchstaben"}));
    assert!(!f && t.contains('K'), "{t}");
    // nicht im Katalog
    assert!(
        werkzeug(
            &s,
            "befehl_ausfuehren",
            json!({"befehl": "db-kicad", "datei": "p.json"})
        )
        .1
    );
}

#[test]
fn ordner_wird_eingehalten() {
    let o = ordner("sperre");
    let s = server(&o);
    let (t, f) = werkzeug(
        &s,
        "befehl_ausfuehren",
        json!({"befehl": "neu", "datei": "../draussen.json"}),
    );
    assert!(f);
    assert!(t.contains("außerhalb"), "{t}");
}

#[test]
fn probe_aendert_nichts() {
    let (s, o) = mit_plan("probe");
    let vorher = std::fs::read_to_string(o.join("p.json")).unwrap();
    let (t, f) = werkzeug(
        &s,
        "befehl_ausfuehren",
        json!({"befehl": "umbenennen", "datei": "p.json", "angaben": ["-K1", "-K7"], "probe": true}),
    );
    assert!(!f, "{t}");
    assert_eq!(std::fs::read_to_string(o.join("p.json")).unwrap(), vorher);
    let (t, f) = werkzeug(
        &s,
        "befehl_ausfuehren",
        json!({"befehl": "umbenennen", "datei": "p.json", "angaben": ["-K1"]}),
    );
    assert!(f && t.contains("braucht 2"), "{t}");
}

#[test]
fn stapel_alle_oder_keine() {
    let (s, o) = mit_plan("stapel");
    let plan = o.join("p.json");
    let vorher = std::fs::read_to_string(&plan).unwrap();
    // Schritt 2 geht schief (-Q9 gibt es nicht): alles zurück
    let (t, f) = werkzeug(
        &s,
        "stapel",
        json!({"datei": "p.json", "schritte": [
            {"befehl": "umbenennen", "angaben": ["-K1", "-K7"]},
            {"befehl": "umbenennen", "angaben": ["-Q9", "-Q8"]}
        ]}),
    );
    assert!(f, "{t}");
    assert!(t.contains("wiederhergestellt"), "{t}");
    assert_eq!(std::fs::read_to_string(&plan).unwrap(), vorher);
    // Lese-Befehl im Stapel: abgelehnt, bevor etwas passiert
    let (_, f) = werkzeug(
        &s,
        "stapel",
        json!({"datei": "p.json", "schritte": [{"befehl": "info"}]}),
    );
    assert!(f);
    // Probe: läuft durch, Plan bleibt
    let ok = json!([
        {"befehl": "umbenennen", "angaben": ["-K1", "-K7"]},
        {"befehl": "leitungen-beschriften"}
    ]);
    let (t, f) = werkzeug(
        &s,
        "stapel",
        json!({"datei": "p.json", "schritte": ok, "probe": true}),
    );
    assert!(!f && t.contains("Probe"), "{t}");
    assert_eq!(std::fs::read_to_string(&plan).unwrap(), vorher);
    // Echt: gespeichert
    let (t, f) = werkzeug(&s, "stapel", json!({"datei": "p.json", "schritte": ok}));
    assert!(!f, "{t}");
    assert!(std::fs::read_to_string(&plan).unwrap().contains("-K7"));
}

#[test]
fn plan_ansehen_gibt_json() {
    let (s, _) = mit_plan("ansehen");
    let (t, f) = werkzeug(&s, "plan_ansehen", json!({"datei": "p.json"}));
    assert!(!f, "{t}");
    let v: Value = serde_json::from_str(&t).unwrap();
    assert!(v["info"].is_object(), "{t}");
    assert!(v["fehlerfrei"].is_boolean());
    assert!(werkzeug(&s, "plan_ansehen", json!({"datei": "fehlt.json"})).1);
}

#[test]
fn datei_lesen_und_schreiben() {
    let (s, _) = mit_plan("datei");
    let (inhalt, f) = werkzeug(&s, "plan_datei_lesen", json!({"datei": "p.json"}));
    assert!(!f);
    let (t, f) = werkzeug(
        &s,
        "plan_datei_schreiben",
        json!({"datei": "q.json", "inhalt": inhalt}),
    );
    assert!(!f, "{t}");
    assert!(!werkzeug(&s, "plan_ansehen", json!({"datei": "q.json"})).1);
    // Müll wird nicht gespeichert
    let (_, f) = werkzeug(
        &s,
        "plan_datei_schreiben",
        json!({"datei": "q.json", "inhalt": "{}x"}),
    );
    assert!(f);
    assert!(werkzeug(&s, "plan_datei_lesen", json!({"datei": "fehlt.json"})).1);
}

#[test]
fn blatt_bild_kommt_als_png() {
    let (s, _) = mit_plan("bild");
    let a = frage(
        &s,
        "tools/call",
        json!({"name": "blatt_bild", "arguments": {"datei": "p.json", "blatt": 1}}),
    );
    let c = &a["result"]["content"];
    assert_eq!(c[0]["type"], "image");
    assert_eq!(c[0]["mimeType"], "image/png");
    assert!(c[0]["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    assert_eq!(c[1]["type"], "text");
}
