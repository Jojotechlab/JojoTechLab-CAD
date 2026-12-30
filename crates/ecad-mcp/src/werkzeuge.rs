//! Werkzeuge (MCP "tools"). Wenige Kern-Werkzeuge, der Rest steckt im
//! Befehls-Katalog:
//!
//! ```text
//! befehle_finden     ─▶ Katalog durchsuchen
//! befehl_ausfuehren  ─▶ ein ecad-Befehl
//! stapel             ─▶ mehrere Änderungen: alle oder keine (Rückgängig)
//! plan_ansehen       ─▶ Übersicht + Prüfung in einem
//! plan_datei_lesen   ─▶ Plan als JSON
//! plan_datei_schreiben ─▶ Plan als JSON speichern (vorher geprüft)
//! plan_bearbeiten    ─▶ Bauteile setzen, Leitungen ziehen … (alle oder keine)
//! symbole_finden     ─▶ Symbole aus Plan und Bibliothek mit Pins
//! blatt_lesen        ─▶ ein Blatt mit Pin-Positionen (zum Zeichnen)
//! blatt_bild         ─▶ ein Blatt als PNG-Bild (Claude sieht den Plan)
//! ```
//!
//! Ist der MCP im Editor ausgeschaltet (`ecad_format::mcp_sperre`), geht nur Lesen.

use serde_json::{Value, json};

use crate::katalog::{self, Art};
use crate::pfade::Pfade;

/// Ergebnis eines Werkzeugs: Text und ob es ein Fehler war.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    pub text: String,
    pub fehler: bool,
    /// Bild als PNG (z. B. `blatt_bild`), geht als MCP-Bild an Claude
    pub bild: Option<Vec<u8>>,
}

impl Ergebnis {
    pub fn ok(text: impl Into<String>) -> Ergebnis {
        Ergebnis {
            text: text.into(),
            fehler: false,
            bild: None,
        }
    }

    pub fn fehler(text: impl Into<String>) -> Ergebnis {
        Ergebnis {
            text: text.into(),
            fehler: true,
            bild: None,
        }
    }
}

const DATEI: &str = "Pfad zur Plan-Datei (.json), relativ zum erlaubten Ordner";

/// Namen aller Werkzeuge.
pub const NAMEN: &[&str] = &[
    "befehle_finden",
    "befehl_ausfuehren",
    "stapel",
    "plan_ansehen",
    "plan_datei_lesen",
    "plan_datei_schreiben",
    "plan_bearbeiten",
    "symbole_finden",
    "blatt_lesen",
    "blatt_bild",
];

/// Liste aller Werkzeuge für `tools/list`.
pub fn liste() -> Value {
    let lesen = json!({"readOnlyHint": true, "destructiveHint": false});
    let aendern = json!({"readOnlyHint": false, "destructiveHint": true});
    let angaben = json!({"type": "array", "items": {"type": "string"},
        "description": "Zusatz-Angaben, siehe befehle_finden"});
    json!([
        {
            "name": "befehle_finden",
            "title": "Befehle finden",
            "description": "Durchsucht alle JojoTechLab-CAD-Befehle (lesen, ändern, Datenbank). Zeigt je Befehl die Angaben. Gut als erster Schritt.",
            "inputSchema": {"type": "object", "properties": {
                "suche": {"type": "string", "description": "Suchwort, z. B. kabel, klemme, ändern. Leer = alle."}
            }},
            "annotations": lesen
        },
        {
            "name": "befehl_ausfuehren",
            "title": "Befehl ausführen",
            "description": "Führt einen JojoTechLab-CAD-Befehl aus (Namen aus befehle_finden). Änderungen erst mit probe=true testen.",
            "inputSchema": {"type": "object", "properties": {
                "befehl": {"type": "string"},
                "datei": {"type": "string", "description": "Plan (.json) oder Datenbank (.db); bei kennbuchstaben nicht nötig"},
                "angaben": angaben,
                "json": {"type": "boolean", "description": "Ausgabe als JSON (wenn der Befehl es kann)"},
                "probe": {"type": "boolean", "description": "Nur zeigen, was sich ändern würde"}
            }, "required": ["befehl"]},
            "annotations": aendern
        },
        {
            "name": "stapel",
            "title": "Mehrere Änderungen",
            "description": "Führt mehrere Änderungen an EINEM Plan nacheinander aus: alle oder keine. Geht ein Schritt schief, wird der Plan wiederhergestellt. Danach wird der Plan geprüft.",
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI},
                "schritte": {"type": "array", "items": {"type": "object", "properties": {
                    "befehl": {"type": "string"},
                    "angaben": angaben
                }, "required": ["befehl"]}},
                "probe": {"type": "boolean", "description": "Alles ausprobieren, danach Plan unverändert lassen"}
            }, "required": ["datei", "schritte"]},
            "annotations": aendern
        },
        {
            "name": "plan_ansehen",
            "title": "Plan ansehen",
            "description": "Übersicht (Blätter, Bauteile, Leitungen) und Prüfung eines Plans in einem JSON. Die Prüfung ist nur eine Hilfe: Anlagen muss immer eine Elektrofachkraft prüfen.",
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI}
            }, "required": ["datei"]},
            "annotations": lesen
        },
        {
            "name": "plan_datei_lesen",
            "title": "Plan-JSON lesen",
            "description": "Gibt die ganze Plan-Datei als JSON-Text zurück, z. B. um Bauteile zu setzen.",
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI}
            }, "required": ["datei"]},
            "annotations": lesen
        },
        {
            "name": "plan_datei_schreiben",
            "title": "Plan-JSON schreiben",
            "description": "Speichert einen ganzen Plan als JSON. Nur gültige Pläne werden gespeichert, die alte Datei wird überschrieben. Danach plan_ansehen aufrufen.",
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI},
                "inhalt": {"type": "string", "description": "Der ganze Plan als JSON-Text"}
            }, "required": ["datei", "inhalt"]},
            "annotations": aendern
        },
        {
            "name": "symbole_finden",
            "title": "Symbole finden",
            "description": "Sucht Symbole im Plan und in der eingebauten Bibliothek (Grund, Schaltschrank, Haus, Basteln). Zeigt Kennbuchstabe und Pins mit Lage in mm (relativ zur Symbol-Mitte).",
            "inputSchema": {"type": "object", "properties": {
                "suche": {"type": "string", "description": "z. B. spule, schliesser, K, klemme. Leer = alle."},
                "datei": {"type": "string", "description": "Plan (optional): dann auch eigene Symbole des Plans"}
            }},
            "annotations": lesen
        },
        {
            "name": "blatt_lesen",
            "title": "Blatt lesen",
            "description": "Ein Blatt mit allen Bauteilen (Pins mit Position in mm), Leitungen, Schienen und Zeichenbereich. Vor plan_bearbeiten aufrufen.",
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI},
                "blatt": {"type": "integer", "description": "Blatt-Nummer ab 1"}
            }, "required": ["datei", "blatt"]},
            "annotations": lesen
        },
        {
            "name": "blatt_bild",
            "title": "Blatt als Bild",
            "description": "Zeigt ein Blatt als PNG-Bild (wie im PDF: Rahmen, Symbole, Leitungen, Texte). Gut zum Kontrollieren nach plan_bearbeiten.",
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI},
                "blatt": {"type": "integer", "description": "Blatt-Nummer ab 1"},
                "pixel_je_mm": {"type": "number", "description": "Auflösung 1 bis 12, Standard 4"}
            }, "required": ["datei", "blatt"]},
            "annotations": lesen
        },
        {
            "name": "plan_bearbeiten",
            "title": "Plan bearbeiten",
            "description": AKTIONEN_TEXT,
            "inputSchema": {"type": "object", "properties": {
                "datei": {"type": "string", "description": DATEI},
                "aktionen": {"type": "array", "items": {"type": "object", "properties": {
                    "tun": {"type": "string", "enum": crate::zeichnen::AKTIONEN}
                }, "required": ["tun"]}},
                "probe": {"type": "boolean", "description": "Nur testen, nichts speichern"}
            }, "required": ["datei", "aktionen"]},
            "annotations": aendern
        }
    ])
}

/// Beschreibung von `plan_bearbeiten` mit allen Aktionen.
const AKTIONEN_TEXT: &str = "Zeichnet im Plan: alle Aktionen oder keine (bei Fehler wird nichts gespeichert). \
Maße in mm, blatt = Nummer ab 1 oder Name. Aktionen (Feld \"tun\"): \
blatt_anlegen {name} · \
bauteil_setzen {blatt, symbol, x, y, kennzeichen?, drehung? 0/90/180/270, gespiegelt?, funktion?, wert? z. B. \"1k\", artikel?} (ohne Kennzeichen: nächstes freies, z. B. -K3; Antwort zeigt die Pins) · \
leitung_ziehen {blatt, von, nach, ueber?} mit von/nach = \"-K1:A1\" (Pin; Klemme: \"-X1:3:1\"), [x, y] oder {\"schiene\": \"L1\"}; ohne ueber kommt ein Knick · \
schiene_setzen {blatt, potenzial, y} · \
bauteil_verschieben {kennzeichen, symbol?, x, y} · bauteil_drehen {kennzeichen, symbol?} · \
bauteil_spiegeln {kennzeichen, symbol?, richtung? \"seitlich\" (links/rechts) oder \"hoch\" (oben/unten)} · \
bauteil_loeschen {kennzeichen, symbol?} · leitung_loeschen {blatt, bei: [x, y]}. \
Danach plan_ansehen. Sicherheit: Pläne prüft immer eine Elektrofachkraft.";

/// Gibt es ein Werkzeug mit diesem Namen?
pub fn gibt_es(name: &str) -> bool {
    NAMEN.contains(&name)
}

/// Text-Angabe holen (Pflicht).
pub(crate) fn text<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    args.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Angabe \"{name}\" fehlt"))
}

/// Ja/Nein-Angabe holen (Standard: nein).
pub(crate) fn schalter(args: &Value, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

/// Liste von Texten holen (fehlt = leer). Zahlen werden zu Text.
pub(crate) fn texte(args: &Value, name: &str) -> Result<Vec<String>, String> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| match x {
                Value::String(s) => Ok(s.clone()),
                Value::Number(n) => Ok(n.to_string()),
                _ => Err(format!("\"{name}\" darf nur Texte enthalten")),
            })
            .collect(),
        Some(_) => Err(format!("\"{name}\" muss eine Liste sein")),
    }
}

/// Pfad-Angabe auflösen.
pub(crate) fn datei(args: &Value, feld: &str, pfade: &Pfade) -> Result<String, String> {
    let p = pfade.aufloesen(text(args, feld)?)?;
    Ok(p.to_string_lossy().into_owned())
}

/// Ein Werkzeug aufrufen.
pub fn aufrufen(name: &str, args: &Value, pfade: &Pfade) -> Ergebnis {
    let r = match name {
        "befehle_finden" => {
            let s = args.get("suche").and_then(Value::as_str).unwrap_or("");
            Ok(Ergebnis::ok(
                serde_json::to_string_pretty(&katalog::suchen(s)).unwrap_or_default(),
            ))
        }
        "befehl_ausfuehren" => ausfuehren(args, pfade),
        "stapel" => crate::stapel::ausfuehren(args, pfade),
        "plan_ansehen" => datei(args, "datei", pfade).map(|d| ansehen(&d)),
        "plan_datei_lesen" => datei(args, "datei", pfade).map(|d| crate::datei::lesen(&d)),
        "plan_datei_schreiben" => datei(args, "datei", pfade).and_then(|d| {
            crate::sperre::pruefen(&d)?;
            Ok(crate::datei::schreiben(&d, text(args, "inhalt")?))
        }),
        "plan_bearbeiten" => crate::zeichnen::ausfuehren(args, pfade),
        "symbole_finden" => symbole_finden(args, pfade),
        "blatt_lesen" => blatt_lesen(args, pfade),
        "blatt_bild" => blatt_bild(args, pfade),
        _ => Err(format!("Werkzeug \"{name}\" gibt es nicht")),
    };
    r.unwrap_or_else(|e| Ergebnis::fehler(format!("Fehler: {e}")))
}

/// `befehl_ausfuehren`: Befehl im Katalog suchen, prüfen, ausführen.
fn ausfuehren(args: &Value, pfade: &Pfade) -> Result<Ergebnis, String> {
    let name = text(args, "befehl")?;
    let befehl = katalog::finden(name)
        .ok_or_else(|| format!("Befehl \"{name}\" gibt es nicht (siehe befehle_finden)"))?;
    let d = if befehl.art == Art::OhneDatei {
        None
    } else {
        Some(datei(args, "datei", pfade)?)
    };
    // Ändern und Anlegen nur, wenn der MCP im Editor an ist
    if let (Art::Aendern | Art::Anlegen, Some(p)) = (befehl.art, &d) {
        crate::sperre::pruefen(p)?;
    }
    let probe = schalter(args, "probe");
    if probe && befehl.art != Art::Aendern {
        return Err(format!("{name}: probe gibt es nur bei Änderungen"));
    }
    let pfad = d.clone();
    let a = katalog::argumente(befehl, d, &texte(args, "angaben")?, schalter(args, "json"))?;
    match (probe, pfad) {
        (true, Some(p)) => Ok(probe_lauf(&p, &a)),
        _ => Ok(ecad(&a)),
    }
}

/// Probe: Plan sichern, Befehl echt ausführen, Ergebnis zeigen,
/// Plan wieder zurückschreiben.
fn probe_lauf(pfad: &str, a: &[String]) -> Ergebnis {
    let sicherung = match std::fs::read(pfad) {
        Ok(s) => s,
        Err(e) => return Ergebnis::fehler(format!("Fehler: {pfad}: {e}")),
    };
    let mut e = ecad(a);
    match ecad_format::sicher_schreiben(pfad, &sicherung) {
        Ok(()) => e.text = format!("PROBE (nichts gespeichert):\n{}", e.text),
        Err(f) => {
            e.text = format!(
                "ACHTUNG: Probe konnte Plan nicht zurückschreiben: {f}\n{}",
                e.text
            );
            e.fehler = true;
        }
    }
    e
}

/// `symbole_finden`: Bibliothek (und Plan, wenn angegeben) durchsuchen.
fn symbole_finden(args: &Value, pfade: &Pfade) -> Result<Ergebnis, String> {
    let s = args.get("suche").and_then(Value::as_str).unwrap_or("");
    let plan = match args.get("datei").and_then(Value::as_str) {
        Some(_) => {
            let d = datei(args, "datei", pfade)?;
            Some(ecad_format::laden(&d).map_err(|e| format!("{d}: {e}"))?)
        }
        None => None,
    };
    let v = crate::bibliothek::suchen(plan.as_ref(), s);
    Ok(Ergebnis::ok(
        serde_json::to_string_pretty(&v).unwrap_or_default(),
    ))
}

/// `blatt_lesen`: ein Blatt mit Pin-Positionen.
fn blatt_lesen(args: &Value, pfade: &Pfade) -> Result<Ergebnis, String> {
    let d = datei(args, "datei", pfade)?;
    let nr = args
        .get("blatt")
        .and_then(Value::as_u64)
        .ok_or("Angabe \"blatt\" fehlt (Nummer ab 1)")? as usize;
    let p = ecad_format::laden(&d).map_err(|e| format!("{d}: {e}"))?;
    let v = crate::lesen::blatt(&p, nr)?;
    Ok(Ergebnis::ok(
        serde_json::to_string_pretty(&v).unwrap_or_default(),
    ))
}

/// `blatt_bild`: Blatt als PNG.
fn blatt_bild(args: &Value, pfade: &Pfade) -> Result<Ergebnis, String> {
    let d = datei(args, "datei", pfade)?;
    let nr = args
        .get("blatt")
        .and_then(Value::as_u64)
        .ok_or("Angabe \"blatt\" fehlt (Nummer ab 1)")? as usize;
    let s = args
        .get("pixel_je_mm")
        .and_then(Value::as_f64)
        .map_or(crate::bild::STANDARD_PX_JE_MM, |v| v as f32);
    let p = ecad_format::laden(&d).map_err(|e| format!("{d}: {e}"))?;
    let png = crate::bild::blatt_png(&p, nr, s)?;
    let name = &p.blaetter[nr - 1].name;
    let mut e = Ergebnis::ok(format!(
        "Blatt {nr} \"{name}\" ({} KB PNG)",
        png.len() / 1024
    ));
    e.bild = Some(png);
    Ok(e)
}

/// `plan_ansehen`: info + pruefen als ein JSON.
fn ansehen(datei: &str) -> Ergebnis {
    let info = ecad_cli::ausfuehren(&["info".into(), datei.into(), "--json".into()]);
    if info.code == ecad_cli::CODE_AUFRUF {
        return Ergebnis::fehler(info.text);
    }
    let pruef = ecad_cli::ausfuehren(&["pruefen".into(), datei.into(), "--json".into()]);
    let wert = |t: &str| serde_json::from_str::<Value>(t).unwrap_or_else(|_| json!(t));
    let alles = json!({
        "info": wert(&info.text),
        "pruefung": wert(&pruef.text),
        "fehlerfrei": pruef.code == ecad_cli::CODE_OK,
        "hinweis": "Die Prüfung ist nur eine Hilfe. Anlagen muss eine Elektrofachkraft prüfen."
    });
    Ergebnis::ok(serde_json::to_string_pretty(&alles).unwrap_or_default())
}

/// `ecad` im selben Programm ausführen (kein extra Prozess nötig).
pub(crate) fn ecad(befehl: &[String]) -> Ergebnis {
    let aus = ecad_cli::ausfuehren(befehl);
    // Ende-Code 1 = Plan hat Fehler: gültiges Ergebnis, kein Werkzeug-Fehler
    Ergebnis {
        text: aus.text,
        fehler: aus.code == ecad_cli::CODE_AUFRUF,
        bild: None,
    }
}
