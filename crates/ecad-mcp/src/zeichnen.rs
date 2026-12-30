//! `plan_bearbeiten`: Bauteile setzen, Leitungen ziehen, Schienen, Blätter …
//! Alle Aktionen laufen im Speicher. Nur wenn alle klappen, wird gespeichert
//! (alles oder nichts).
//!
//! ```text
//! laden ─▶ Aktion 1 ─▶ Aktion 2 ─▶ … ─▶ speichern ─▶ Bericht
//!             │ Fehler   │ Fehler
//!             └────┬─────┘
//!          nichts gespeichert
//! ```
//!
//! Maße in mm, Blatt = Nummer (1, 2 …) oder Name.

use ecad_core::{Drehung, Id, Laenge, Lage, Projekt, Punkt};
use serde_json::Value;

use crate::bibliothek;
use crate::pfade::Pfade;
use crate::werkzeuge::{Ergebnis, datei, schalter};

/// Höchstens so viele Aktionen auf einmal.
pub const MAX_AKTIONEN: usize = 500;

/// Namen der Aktionen (für Beschreibung und Fehlermeldung).
pub const AKTIONEN: &[&str] = &[
    "blatt_anlegen",
    "bauteil_setzen",
    "leitung_ziehen",
    "schiene_setzen",
    "bauteil_verschieben",
    "bauteil_drehen",
    "bauteil_spiegeln",
    "bauteil_loeschen",
    "leitung_loeschen",
];

pub fn ausfuehren(args: &Value, pfade: &Pfade) -> Result<Ergebnis, String> {
    let pfad = datei(args, "datei", pfade)?;
    crate::sperre::pruefen(&pfad)?;
    let aktionen = args
        .get("aktionen")
        .and_then(Value::as_array)
        .ok_or("Angabe \"aktionen\" fehlt (Liste)")?;
    if aktionen.is_empty() || aktionen.len() > MAX_AKTIONEN {
        return Err(format!("\"aktionen\": 1 bis {MAX_AKTIONEN} Einträge"));
    }
    let mut p = ecad_format::laden(&pfad).map_err(|e| format!("{pfad}: {e}"))?;
    let mut bericht = String::new();
    for (i, a) in aktionen.iter().enumerate() {
        match aktion(&mut p, a) {
            Ok(text) => bericht.push_str(&format!("{}: {text}\n", i + 1)),
            Err(e) => {
                return Ok(Ergebnis::fehler(format!(
                    "{bericht}Aktion {} ging schief: {e}\nNichts gespeichert.",
                    i + 1
                )));
            }
        }
    }
    if schalter(args, "probe") {
        bericht.push_str("PROBE: alles ginge, nichts gespeichert.\n");
    } else {
        ecad_format::speichern(&p, &pfad).map_err(|e| format!("{pfad}: {e}"))?;
        bericht.push_str(&format!(
            "Gespeichert ({} Aktionen). Tipp: plan_ansehen.\n",
            aktionen.len()
        ));
    }
    Ok(Ergebnis::ok(bericht))
}

/// Eine Aktion ausführen. Ergebnis = kurzer Text für den Bericht.
fn aktion(p: &mut Projekt, a: &Value) -> Result<String, String> {
    let tun = text(a, "tun")?;
    match tun {
        "blatt_anlegen" => {
            let name = text(a, "name")?;
            p.blatt_anlegen(name);
            Ok(format!("Blatt {} \"{name}\" angelegt", p.blaetter.len()))
        }
        "bauteil_setzen" => setzen(p, a),
        "leitung_ziehen" => ziehen(p, a),
        "schiene_setzen" => {
            let b = blatt(p, a)?;
            let pot = text(a, "potenzial")?;
            let y = mm(a, "y")?;
            p.schiene_setzen(b, pot, y).map_err(|e| e.to_string())?;
            Ok(format!("Schiene {pot} bei y = {} mm", y.als_mm()))
        }
        "bauteil_verschieben" => {
            let (id, k) = bauteil(p, a)?;
            let ziel = Punkt::neu(mm(a, "x")?, mm(a, "y")?);
            p.bauteil_verschieben(id, ziel).map_err(|e| e.to_string())?;
            Ok(format!("{k} verschoben (Leitungen gehen mit)"))
        }
        "bauteil_drehen" => {
            let (id, k) = bauteil(p, a)?;
            let getauscht = p.bauteil_drehen(id).map_err(|e| e.to_string())?;
            Ok(format!("{k} um 90° gedreht{}", tausch_hinweis(&getauscht)))
        }
        "bauteil_spiegeln" => {
            let (id, k) = bauteil(p, a)?;
            let seitlich = match a.get("richtung").and_then(Value::as_str) {
                None | Some("seitlich") => true,
                Some("hoch") => false,
                Some(r) => return Err(format!("richtung \"{r}\": erlaubt seitlich, hoch")),
            };
            let getauscht = p.bauteil_spiegeln(id, seitlich);
            let hinweis = tausch_hinweis(&getauscht.map_err(|e| e.to_string())?);
            Ok(format!("{k} gespiegelt{hinweis}"))
        }
        "bauteil_loeschen" => {
            let (id, k) = bauteil(p, a)?;
            p.bauteil_loeschen(id).map_err(|e| e.to_string())?;
            Ok(format!("{k} gelöscht"))
        }
        "leitung_loeschen" => {
            let b = blatt(p, a)?;
            let bei = punkt(a.get("bei").ok_or("Angabe \"bei\" fehlt ([x, y] in mm)")?)?;
            let id = p
                .blatt(b)
                .and_then(|bl| {
                    bl.leitungen.iter().find(|l| {
                        l.strecken()
                            .any(|(s, e)| ecad_core::geometrie::auf_strecke(bei, s, e))
                    })
                })
                .map(|l| l.id)
                .ok_or("an diesem Punkt liegt keine Leitung")?;
            p.leitung_loeschen(id).map_err(|e| e.to_string())?;
            Ok("Leitung gelöscht".into())
        }
        _ => Err(format!(
            "\"{tun}\" gibt es nicht. Erlaubt: {}",
            AKTIONEN.join(", ")
        )),
    }
}

/// Leitungen bleiben liegen, wenn Anschlüsse nur die Plätze tauschen: dazusagen.
fn tausch_hinweis(getauscht: &ecad_core::Getauscht) -> String {
    if getauscht.is_empty() {
        return String::new();
    }
    let paare = ecad_core::getauscht_text(getauscht);
    format!(". Achtung, Anschlüsse getauscht ({paare}): Leitungen prüfen")
}

/// `bauteil_setzen`: Symbol (aus Plan oder Bibliothek) auf ein Blatt.
fn setzen(p: &mut Projekt, a: &Value) -> Result<String, String> {
    let b = blatt(p, a)?;
    let symbol = text(a, "symbol")?;
    bibliothek::bereitstellen(p, symbol)?;
    let kennzeichen = match a.get("kennzeichen").and_then(Value::as_str) {
        Some(k) if !k.trim().is_empty() => k.trim().to_string(),
        _ => p.naechstes_kennzeichen(&p.symbole[symbol].kennbuchstabe.clone()),
    };
    let drehung = match a.get("drehung").and_then(Value::as_i64).unwrap_or(0) {
        0 => Drehung::Grad0,
        90 => Drehung::Grad90,
        180 => Drehung::Grad180,
        270 => Drehung::Grad270,
        d => return Err(format!("drehung {d}: erlaubt 0, 90, 180, 270")),
    };
    let lage = Lage {
        position: Punkt::neu(mm(a, "x")?, mm(a, "y")?),
        drehung,
        gespiegelt: a
            .get("gespiegelt")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let id = p
        .bauteil_setzen(b, symbol, kennzeichen.clone(), lage)
        .map_err(|e| e.to_string())?;
    if let Some(f) = a.get("funktion").and_then(Value::as_str) {
        p.funktion_setzen(id, f).map_err(|e| e.to_string())?;
    }
    if let Some(w) = a.get("wert").and_then(Value::as_str) {
        p.daten_setzen(id, ecad_core::WERT, w)
            .map_err(|e| e.to_string())?;
    }
    if let Some(t) = a.get("artikel").and_then(Value::as_str) {
        let art = ecad_core::Artikel {
            bezeichnung: t.to_string(),
            ..Default::default()
        };
        p.artikel_setzen(id, Some(art)).map_err(|e| e.to_string())?;
    }
    // Pins gleich mitliefern: dann kann Claude sofort Leitungen ziehen
    let t = p.bauteil_nach_id(id).ok_or("Bauteil fehlt")?;
    let pins: Vec<String> = p
        .pins_von(t)
        .iter()
        .filter_map(|n| {
            p.pin_position(t, n)
                .map(|q| format!("{n} ({}|{})", q.x.als_mm(), q.y.als_mm()))
        })
        .collect();
    Ok(format!(
        "{kennzeichen} ({symbol}) gesetzt, Pins: {}",
        pins.join(", ")
    ))
}

/// Ende einer Leitung: Pin, Punkt oder Schiene.
enum Ende {
    Punkt(Punkt),
    Schiene(String),
}

/// `leitung_ziehen`: von/nach = "-K1:A1", [x, y] oder {"schiene": "L1"}.
/// Ohne "ueber" wird mit einem Knick verbunden (erst senkrecht, dann waagerecht).
fn ziehen(p: &mut Projekt, a: &Value) -> Result<String, String> {
    let b = blatt(p, a)?;
    let von = ende(p, b, a.get("von").ok_or("Angabe \"von\" fehlt")?)?;
    let nach = ende(p, b, a.get("nach").ok_or("Angabe \"nach\" fehlt")?)?;
    let ueber: Vec<Punkt> = match a.get("ueber") {
        Some(Value::Array(l)) => l.iter().map(punkt).collect::<Result<_, _>>()?,
        None | Some(Value::Null) => Vec::new(),
        Some(_) => return Err("\"ueber\" muss eine Liste von [x, y] sein".into()),
    };
    // Schiene: senkrecht vom anderen Ende (oder Zwischenpunkt) auf die Schiene
    let (start, ziel) = match (von, nach) {
        (Ende::Punkt(s), Ende::Punkt(z)) => (s, z),
        (Ende::Punkt(s), Ende::Schiene(n)) => {
            let x = ueber.last().copied().unwrap_or(s).x;
            (s, auf_schiene(p, b, &n, x)?)
        }
        (Ende::Schiene(n), Ende::Punkt(z)) => {
            let x = ueber.first().copied().unwrap_or(z).x;
            (auf_schiene(p, b, &n, x)?, z)
        }
        _ => return Err("nur ein Ende darf eine Schiene sein".into()),
    };
    let mut punkte = vec![start];
    punkte.extend(ueber);
    let letzter = *punkte.last().expect("mindestens ein Punkt");
    if letzter.x != ziel.x && letzter.y != ziel.y {
        punkte.push(Punkt::neu(letzter.x, ziel.y)); // Knick
    }
    punkte.push(ziel);
    p.leitung_ziehen(b, &punkte).map_err(|e| e.to_string())?;
    Ok(format!("Leitung mit {} Punkten gezogen", punkte.len()))
}

fn ende(p: &Projekt, b: Id, v: &Value) -> Result<Ende, String> {
    match v {
        Value::String(s) => pin(p, b, s).map(Ende::Punkt),
        Value::Array(_) => punkt(v).map(Ende::Punkt),
        Value::Object(o) => o
            .get("schiene")
            .and_then(Value::as_str)
            .map(|n| Ende::Schiene(n.to_string()))
            .ok_or_else(|| "Objekt braucht \"schiene\"".to_string()),
        _ => Err("Ende = \"-K1:A1\", [x, y] oder {\"schiene\": \"L1\"}".into()),
    }
}

/// Punkt auf der Schiene `name` bei `x`.
fn auf_schiene(p: &Projekt, b: Id, name: &str, x: Laenge) -> Result<Punkt, String> {
    p.blatt(b)
        .and_then(|bl| {
            bl.schienen
                .iter()
                .find(|s| s.potenzial == name && s.von <= x && x <= s.bis)
        })
        .map(|s| Punkt::neu(x, s.y))
        .ok_or_else(|| format!("keine Schiene {name} bei x = {} mm", x.als_mm()))
}

/// "-K1:A1" → Pin-Position. Bei Klemmen: "-X1:3:1" (Kennzeichen -X1:3, Pin 1).
fn pin(p: &Projekt, b: Id, text: &str) -> Result<Punkt, String> {
    let (k, n) = text
        .rsplit_once(':')
        .ok_or_else(|| format!("\"{text}\": Form \"-K1:A1\" (Kennzeichen:Pin)"))?;
    let bl = p.blatt(b).ok_or("Blatt fehlt")?;
    bl.bauteile
        .iter()
        .filter(|t| t.kennzeichen == k)
        .find_map(|t| p.pin_position(t, n))
        .ok_or_else(|| format!("Pin {text} gibt es auf diesem Blatt nicht"))
}

/// Bauteil über "kennzeichen" (und bei Geräteteilen "symbol") finden.
fn bauteil(p: &Projekt, a: &Value) -> Result<(Id, String), String> {
    let k = text(a, "kennzeichen")?;
    let symbol = a.get("symbol").and_then(Value::as_str);
    let treffer: Vec<_> = p
        .blaetter
        .iter()
        .flat_map(|b| &b.bauteile)
        .filter(|t| t.kennzeichen == k && symbol.is_none_or(|s| t.symbol == s))
        .collect();
    match treffer.as_slice() {
        [t] => Ok((t.id, k.to_string())),
        [] => Err(format!("Bauteil {k} gibt es nicht")),
        _ => Err(format!(
            "{k} gibt es mehrfach (Geräteteile): bitte \"symbol\" angeben"
        )),
    }
}

/// Blatt aus Nummer (1 …) oder Name. Fehlt die Angabe: Blatt 1.
fn blatt(p: &Projekt, a: &Value) -> Result<Id, String> {
    let gefunden = match a.get("blatt") {
        None | Some(Value::Null) => p.blaetter.first(),
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|n| p.blaetter.get((n as usize).checked_sub(1)?)),
        Some(Value::String(s)) => p.blaetter.iter().find(|b| &b.name == s),
        Some(_) => None,
    };
    gefunden.map(|b| b.id).ok_or_else(|| {
        format!(
            "Blatt {} gibt es nicht",
            a.get("blatt").unwrap_or(&Value::Null)
        )
    })
}

fn text<'a>(a: &'a Value, name: &str) -> Result<&'a str, String> {
    a.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Angabe \"{name}\" fehlt"))
}

/// Maß in mm aus einer Zahl.
fn mm(a: &Value, name: &str) -> Result<Laenge, String> {
    a.get(name)
        .and_then(Value::as_f64)
        .map(Laenge::mm_f)
        .ok_or_else(|| format!("Angabe \"{name}\" fehlt (Zahl in mm)"))
}

/// [x, y] in mm.
fn punkt(v: &Value) -> Result<Punkt, String> {
    match v.as_array().map(Vec::as_slice) {
        Some([x, y]) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => Ok(Punkt::mm_f(x, y)),
            _ => Err("Punkt = [x, y] mit Zahlen".into()),
        },
        _ => Err("Punkt = [x, y] in mm".into()),
    }
}

#[cfg(test)]
#[path = "zeichnen_tests.rs"]
mod tests;
