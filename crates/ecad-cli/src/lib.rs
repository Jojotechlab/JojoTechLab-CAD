//! Kommandozeile `ecad`: Pläne ohne Fenster lesen, prüfen und ändern.
//!
//! Alles hier ist testbar: `ausfuehren` bekommt die Argumente und gibt Text
//! und Ende-Code zurück. `main.rs` druckt nur noch.

pub mod aendern;
pub mod aufbau;
pub mod bericht;
pub mod berichte;
pub mod blaetter;
pub mod db;
pub mod gerber;
pub mod haus;
mod hilfe;
pub mod katalog;
pub mod pdf;
pub mod pruefen;
pub mod querverweise;
pub mod schrank;
pub mod symbole;

use std::path::{Path, PathBuf};

use ecad_core::Projekt;

pub use hilfe::HILFE;

/// Ende-Codes für Skripte.
pub const CODE_OK: u8 = 0;
/// `pruefen` hat Fehler gefunden.
pub const CODE_PLANFEHLER: u8 = 1;
/// Falscher Aufruf oder Datei nicht lesbar.
pub const CODE_AUFRUF: u8 = 2;

/// Ergebnis eines Befehls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausgabe {
    pub text: String,
    pub code: u8,
}

impl Ausgabe {
    fn ok(text: impl Into<String>) -> Ausgabe {
        Ausgabe {
            text: text.into(),
            code: CODE_OK,
        }
    }

    fn fehler(text: impl Into<String>) -> Ausgabe {
        Ausgabe {
            text: text.into(),
            code: CODE_AUFRUF,
        }
    }
}

/// Argumente getrennt in Wörter und Schalter (`--json`).
/// Achtung: "-K1" ist ein Kennzeichen, kein Schalter. Nur "--" zählt als Schalter.
struct Argumente {
    woerter: Vec<String>,
    json: bool,
    probe: bool,
}

fn zerlegen(args: &[String]) -> Result<Argumente, String> {
    let mut woerter = Vec::new();
    let mut json = false;
    let mut probe = false;
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            "--probe" => probe = true,
            s if s.starts_with("--") => return Err(format!("Unbekannter Schalter: {s}")),
            _ => woerter.push(a.clone()),
        }
    }
    Ok(Argumente {
        woerter,
        json,
        probe,
    })
}

fn laden(pfad: &Path) -> Result<Projekt, String> {
    ecad_format::laden(pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Bericht als Text oder JSON ausgeben.
fn bericht(json: bool, (text, wert): (String, serde_json::Value)) -> Ausgabe {
    if json {
        Ausgabe::ok(serde_json::to_string_pretty(&wert).unwrap_or_default() + "\n")
    } else {
        Ausgabe::ok(text)
    }
}

/// Einen Befehl ausführen. `args` ohne Programmnamen.
pub fn ausfuehren(args: &[String]) -> Ausgabe {
    // Hilfe und Version vor allem anderen
    if args.iter().any(|x| x == "--help" || x == "-h") || args.is_empty() {
        return Ausgabe::ok(HILFE);
    }
    if args.iter().any(|x| x == "--version" || x == "-V") {
        return Ausgabe::ok(format!("ecad {}\n", ecad_core::VERSION));
    }
    let a = match zerlegen(args) {
        Ok(a) => a,
        Err(e) => return Ausgabe::fehler(format!("{e}\n(siehe ecad --help)\n")),
    };
    let w: Vec<&str> = a.woerter.iter().map(String::as_str).collect();
    if w.is_empty() {
        return Ausgabe::ok(HILFE);
    }
    match ausfuehren_innen(&w, a.json, a.probe) {
        Ok(aus) => aus,
        Err(e) => Ausgabe::fehler(format!("Fehler: {e}\n")),
    }
}

fn ausfuehren_innen(w: &[&str], json: bool, probe: bool) -> Result<Ausgabe, String> {
    let befehl = w[0];
    // Diese Befehle schreiben eigene Dateien und können keine Probe:
    // lieber ablehnen als trotz --probe schreiben.
    let ohne_probe = match befehl {
        "db-neu"
        | "db-kicad"
        | "db-katalog"
        | "db-katalog-loeschen"
        | "pdf"
        | "gerber"
        | "kicad-pcb"
        | "step" => true,
        "bericht" => w.len() > 2,
        "csv" => w.len() > 3,
        _ => false,
    };
    if probe && ohne_probe {
        return Err(format!(
            "{befehl}: --probe geht hier nicht (nichts geschrieben)"
        ));
    }
    let pfad = |n: usize| -> Result<PathBuf, String> {
        w.get(n)
            .map(PathBuf::from)
            .ok_or_else(|| format!("{befehl}: Datei fehlt (siehe ecad --help)"))
    };
    let anzahl = |n: usize| -> Result<(), String> {
        if w.len() == n {
            Ok(())
        } else {
            Err(format!(
                "{befehl}: falsche Anzahl Angaben (siehe ecad --help)"
            ))
        }
    };
    match befehl {
        "pruefen" => {
            anzahl(2)?;
            let p = pfad(1)?;
            match ecad_format::laden(&p) {
                Ok(projekt) => Ok(pruef_bericht(&projekt, json)),
                // Widersprüchliche Datei: Fehler trotzdem als Befunde zeigen
                Err(ecad_format::LadeFehler::Inhalt(liste)) => {
                    let befunde = liste
                        .iter()
                        .map(|f| pruefen::Befund {
                            stufe: pruefen::Stufe::Fehler,
                            blatt: None,
                            text: f.to_string(),
                        })
                        .collect();
                    Ok(befunde_ausgeben(befunde, json))
                }
                Err(e) => Err(format!("{}: {e}", p.display())),
            }
        }
        "pdf" => {
            if !(2..=3).contains(&w.len()) {
                return Err("pdf: <plan.json> [ziel.pdf]".into());
            }
            let ziel = w.get(2).map(PathBuf::from);
            pdf::exportieren(&pfad(1)?, ziel.as_deref()).map(Ausgabe::ok)
        }
        "gerber" => {
            if !(2..=3).contains(&w.len()) {
                return Err("gerber: <plan.json> [ordner]".into());
            }
            let ordner = w.get(2).map(PathBuf::from);
            gerber::exportieren(&pfad(1)?, ordner.as_deref()).map(Ausgabe::ok)
        }
        "kicad-pcb" => {
            if !(2..=3).contains(&w.len()) {
                return Err("kicad-pcb: <plan.json> [ziel.kicad_pcb]".into());
            }
            let ziel = w.get(2).map(PathBuf::from);
            gerber::kicad_pcb(&pfad(1)?, ziel.as_deref()).map(Ausgabe::ok)
        }
        "step" => {
            if !(2..=3).contains(&w.len()) {
                return Err("step: <plan.json> [ziel.step]".into());
            }
            let ziel = w.get(2).map(PathBuf::from);
            gerber::step(&pfad(1)?, ziel.as_deref()).map(Ausgabe::ok)
        }
        "kennbuchstaben" => {
            anzahl(1)?;
            Ok(bericht(json, schrank::kennbuchstaben()))
        }
        "nummerieren" => {
            anzahl(2)?;
            schrank::nummerieren(&pfad(1)?, probe).map(Ausgabe::ok)
        }
        "kabel-neu" => {
            if !(6..=7).contains(&w.len()) {
                return Err("kabel-neu: falsche Anzahl Angaben (siehe ecad --help)".into());
            }
            schrank::kabel_neu(&pfad(1)?, &w[2..], probe).map(Ausgabe::ok)
        }
        "bericht" => {
            if !(2..=3).contains(&w.len()) {
                return Err("bericht: <plan.json> [ziel.md]".into());
            }
            let text = bericht::gesamt(&laden(&pfad(1)?)?);
            match w.get(2) {
                Some(ziel) => std::fs::write(ziel, &text)
                    .map(|_| Ausgabe::ok(format!("Gespeichert: {ziel}\n")))
                    .map_err(|e| format!("{ziel}: {e}")),
                None => Ok(Ausgabe::ok(text)),
            }
        }
        "aufbau-auto" => {
            let masse = match w.len() {
                2 => None,
                4 => Some((
                    w[2].parse()
                        .map_err(|_| format!("Breite \"{}\" ist keine Zahl", w[2]))?,
                    w[3].parse()
                        .map_err(|_| format!("Höhe \"{}\" ist keine Zahl", w[3]))?,
                )),
                _ => return Err("aufbau-auto: <plan.json> [breite höhe]".into()),
            };
            aufbau::automatisch(&pfad(1)?, masse, probe).map(Ausgabe::ok)
        }
        "stromlaufplan-auto" => {
            anzahl(2)?;
            haus::stromlaufplan_auto(&pfad(1)?, probe).map(Ausgabe::ok)
        }
        "querverweise-zuruecksetzen" => {
            if !(2..=3).contains(&w.len()) || w.get(2).is_some_and(|a| *a != "alle") {
                return Err("querverweise-zuruecksetzen: <plan.json> [alle]".into());
            }
            querverweise::zuruecksetzen(&pfad(1)?, w.len() == 3, probe).map(Ausgabe::ok)
        }
        "leitungen-beschriften" => {
            anzahl(2)?;
            schrank::leitungen_beschriften(&pfad(1)?, probe).map(Ausgabe::ok)
        }
        "anschluss-nummer" => {
            anzahl(4)?;
            aendern::anschluss_nummer(&pfad(1)?, w[2], w[3], probe).map(Ausgabe::ok)
        }
        "wert" => {
            anzahl(4)?;
            aendern::wert(&pfad(1)?, w[2], w[3], probe).map(Ausgabe::ok)
        }
        "klemme-funktion" => {
            anzahl(4)?;
            schrank::klemme_funktion(&pfad(1)?, w[2], w[3], probe).map(Ausgabe::ok)
        }
        "kabel-loeschen" => {
            anzahl(3)?;
            schrank::kabel_loeschen(&pfad(1)?, w[2], probe).map(Ausgabe::ok)
        }
        "anlage-ort" => {
            anzahl(5)?;
            schrank::anlage_ort(&pfad(1)?, w[2], w[3], w[4], probe).map(Ausgabe::ok)
        }
        "info" | "netze" | "klemmen" | "kontakte" | "stromkreise" | "raeume" | "stueckliste"
        | "betriebsmittel" | "klemmenplan" | "kabelplan" | "verdrahtung" | "querverweise"
        | "aufbau" | "inhalt" | "verknuepfung" => {
            anzahl(2)?;
            let projekt = laden(&pfad(1)?)?;
            Ok(match befehl {
                "info" => bericht(json, berichte::info(&projekt)),
                "netze" => bericht(json, berichte::netze(&projekt)),
                "klemmen" => bericht(json, berichte::klemmen(&projekt)),
                "kontakte" => bericht(json, berichte::kontakte(&projekt)),
                "raeume" => bericht(json, berichte::raeume(&projekt)),
                "verknuepfung" => bericht(json, haus::verknuepfung(&projekt)),
                "stueckliste" => bericht(json, berichte::stueckliste(&projekt)),
                "betriebsmittel" => bericht(json, schrank::betriebsmittel(&projekt)),
                "klemmenplan" => bericht(json, schrank::klemmenplan(&projekt)),
                "kabelplan" => bericht(json, schrank::kabelplan(&projekt)),
                "verdrahtung" => bericht(json, schrank::verdrahtung(&projekt)),
                "querverweise" => bericht(json, querverweise::bericht(&projekt)),
                "aufbau" => bericht(json, aufbau::bericht(&projekt)),
                "inhalt" => bericht(json, bericht::inhalt(&projekt)),
                _ => bericht(json, berichte::stromkreise(&projekt)),
            })
        }
        "csv" => {
            if !(3..=4).contains(&w.len()) {
                return Err("csv: falsche Anzahl Angaben (siehe ecad --help)".into());
            }
            let projekt = laden(&pfad(1)?)?;
            let text = match w[2] {
                "stueckliste" => {
                    ecad_core::stueckliste::als_csv(&ecad_core::stueckliste::stueckliste(&projekt))
                }
                "stromkreise" => modul_haus::verteiler::als_csv(&projekt),
                "raeume" => modul_haus::raeume::als_csv(&projekt),
                "verknuepfung" => modul_haus::verknuepfung::als_csv(&projekt),
                "klemmen" => {
                    modul_schrank::klemmen::als_csv(&modul_schrank::klemmen::klemmenplan(&projekt))
                }
                "kabel" => modul_schrank::kabel::als_csv(&projekt),
                "leitungen" => modul_schrank::leitungen::als_csv(&projekt),
                "aufbau" => modul_schrank::aufbau::als_csv(&projekt),
                "querverweise" => modul_schrank::querverweise::als_csv(
                    &modul_schrank::querverweise::uebersicht(&projekt),
                ),
                andere => {
                    return Err(format!(
                        "csv: unbekannte Liste \"{andere}\" (stueckliste, stromkreise, raeume, klemmen, kabel, leitungen, querverweise, aufbau, verknuepfung)"
                    ));
                }
            };
            match w.get(3) {
                Some(ziel) => std::fs::write(ziel, &text)
                    .map(|_| Ausgabe::ok(format!("Gespeichert: {ziel}\n")))
                    .map_err(|e| format!("{ziel}: {e}")),
                None => Ok(Ausgabe::ok(text)),
            }
        }
        "neu" => {
            anzahl(2)?;
            aendern::neu(&pfad(1)?, probe).map(Ausgabe::ok)
        }
        "umbenennen" => {
            anzahl(4)?;
            aendern::umbenennen(&pfad(1)?, w[2], w[3], probe).map(Ausgabe::ok)
        }
        "blatt-kopieren" => {
            anzahl(3)?;
            blaetter::kopieren(&pfad(1)?, w[2], probe).map(Ausgabe::ok)
        }
        "blatt-verschieben" => {
            anzahl(4)?;
            blaetter::verschieben(&pfad(1)?, w[2], w[3], probe).map(Ausgabe::ok)
        }
        "blatt-loeschen" => {
            anzahl(3)?;
            blaetter::loeschen(&pfad(1)?, w[2], probe).map(Ausgabe::ok)
        }
        "symbole-erneuern" => {
            symbole::erneuern(&pfad(1)?, w.get(2..).unwrap_or_default(), probe).map(Ausgabe::ok)
        }
        "kicad" => {
            anzahl(3)?;
            aendern::kicad(&pfad(1)?, &pfad(2)?, probe).map(Ausgabe::ok)
        }
        "formatieren" => {
            anzahl(2)?;
            aendern::formatieren(&pfad(1)?, probe).map(Ausgabe::ok)
        }
        "db-neu" => {
            anzahl(2)?;
            db::neu(&pfad(1)?).map(Ausgabe::ok)
        }
        "db-suchen" => {
            if w.len() < 2 {
                return Err("db-suchen: Datei fehlt (siehe ecad --help)".into());
            }
            Ok(bericht(json, db::suchen(&pfad(1)?, &w[2..].join(" "))?))
        }
        "db-zeigen" => {
            anzahl(3)?;
            Ok(bericht(json, db::zeigen(&pfad(1)?, w[2])?))
        }
        "db-kicad" => {
            anzahl(3)?;
            db::kicad(&pfad(1)?, &pfad(2)?).map(Ausgabe::ok)
        }
        "db-katalog" | "db-kataloge" | "db-katalog-loeschen" => {
            db::katalog(w, json).map_err(|e| format!("{befehl}: {e}"))
        }
        anderes => Err(format!("Unbekannter Befehl: {anderes} (siehe ecad --help)")),
    }
}

fn pruef_bericht(projekt: &Projekt, json: bool) -> Ausgabe {
    befunde_ausgeben(pruefen::pruefen(projekt), json)
}

fn befunde_ausgeben(befunde: Vec<pruefen::Befund>, json: bool) -> Ausgabe {
    use pruefen::Stufe;
    let zahl = |s: Stufe| befunde.iter().filter(|b| b.stufe == s).count();
    let (f, w, h) = (
        zahl(Stufe::Fehler),
        zahl(Stufe::Warnung),
        zahl(Stufe::Hinweis),
    );
    let code = if f > 0 { CODE_PLANFEHLER } else { CODE_OK };
    let text = if json {
        let wert = serde_json::json!({
            "fehler": f, "warnungen": w, "hinweise": h, "befunde": befunde,
        });
        serde_json::to_string_pretty(&wert).unwrap_or_default() + "\n"
    } else {
        let mut t = String::new();
        for b in &befunde {
            let stufe = match b.stufe {
                Stufe::Fehler => "FEHLER ",
                Stufe::Warnung => "Warnung",
                Stufe::Hinweis => "Hinweis",
            };
            let ort = b.blatt.map(|n| format!("Blatt {n}: ")).unwrap_or_default();
            t.push_str(&format!("{stufe}  {ort}{}\n", b.text));
        }
        t.push_str(&format!(
            "\n{f} Fehler, {w} Warnungen, {h} Hinweise.\n\
             Nur eine Hilfe: Anlagen muss immer eine Elektrofachkraft prüfen.\n"
        ));
        t
    };
    Ausgabe { text, code }
}

#[cfg(test)]
mod tests;
