//! Eigenes Dateiformat (.ecad, JSON): Projekte speichern und laden.
//!
//! Aufbau einer Datei:
//! ```json
//! { "format": "elektrocad", "version": 1, "projekt": { ... } }
//! ```
//! Längen stehen als ganze Zahl in Nanometern in der Datei.
//! Die Ausgabe ist eingerückt und stabil sortiert, damit Git saubere Diffs zeigt.

pub mod aussehen;
pub mod letzte;
pub mod makro;
pub mod mcp_sperre;
pub mod ordner;
pub mod programm;
mod schreiben;
pub mod symbole;
pub mod vorlage;

pub use schreiben::sicher_schreiben;

use std::fmt;
use std::path::Path;

use ecad_core::{Fehler, Projekt};
use serde::{Deserialize, Serialize};

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Kennung am Dateianfang. Bleibt beim alten Programmnamen, damit alle Pläne lesbar bleiben.
pub const FORMAT_KENNUNG: &str = "elektrocad";

/// Neueste Version des Dateiformats. Bei Änderungen am Format erhöhen.
/// - 1: erste Version
/// - 2: Ein Gerät darf im Grundriss und im Stromlaufplan den gleichen Anschluss
///   haben ("-S3:1"). Ältere Programme halten das für ein doppeltes Kennzeichen.
pub const FORMAT_VERSION: u32 = 2;

/// Mit welcher Version wird gespeichert? So alt wie möglich: Pläne ohne die
/// Neuerung kann auch ein älteres Programm öffnen.
fn version_fuer(projekt: &Projekt) -> u32 {
    if projekt.anschluss_in_beiden_ansichten() {
        2
    } else {
        1
    }
}

/// Übliche Dateiendung.
pub const DATEIENDUNG: &str = "ecad";

#[derive(Serialize)]
struct DateiAus<'a> {
    format: &'a str,
    version: u32,
    projekt: &'a Projekt,
}

#[derive(Deserialize)]
struct DateiEin {
    format: String,
    version: u32,
    projekt: Projekt,
}

/// Fehler beim Laden oder Speichern.
#[derive(Debug)]
pub enum LadeFehler {
    /// Datei konnte nicht gelesen oder geschrieben werden.
    Datei(std::io::Error),
    /// Kein gültiges JSON oder falscher Aufbau.
    Json(serde_json::Error),
    /// Keine JojoTechLab-CAD-Datei.
    FalschesFormat(String),
    /// Datei ist von einer neueren JojoTechLab-CAD-Version.
    ZuNeu(u32),
    /// Inhalt ist widersprüchlich (z. B. doppeltes Kennzeichen).
    Inhalt(Vec<Fehler>),
}

impl fmt::Display for LadeFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LadeFehler::Datei(e) => write!(f, "Dateifehler: {e}"),
            LadeFehler::Json(e) => write!(f, "Datei ist beschädigt: {e}"),
            LadeFehler::FalschesFormat(k) => {
                write!(f, "Keine JojoTechLab-CAD-Datei (Kennung \"{k}\")")
            }
            LadeFehler::ZuNeu(v) => write!(
                f,
                "Datei hat Format-Version {v}, dieses Programm kann nur bis {FORMAT_VERSION}"
            ),
            LadeFehler::Inhalt(liste) => {
                write!(f, "Datei enthält {} Fehler:", liste.len())?;
                for e in liste {
                    write!(f, "\n- {e}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for LadeFehler {}

impl From<std::io::Error> for LadeFehler {
    fn from(e: std::io::Error) -> Self {
        LadeFehler::Datei(e)
    }
}

impl From<serde_json::Error> for LadeFehler {
    fn from(e: serde_json::Error) -> Self {
        LadeFehler::Json(e)
    }
}

/// Projekt als JSON-Text.
pub fn als_text(projekt: &Projekt) -> String {
    let datei = DateiAus {
        format: FORMAT_KENNUNG,
        version: version_fuer(projekt),
        projekt,
    };
    let mut text =
        serde_json::to_string_pretty(&datei).expect("Projekt ist immer als JSON darstellbar");
    text.push('\n'); // Zeilenende am Schluss, freundlich für Git
    text
}

/// Projekt aus JSON-Text lesen und prüfen.
pub fn aus_text(text: &str) -> Result<Projekt, LadeFehler> {
    // Passt der Rest nicht, nur Kennung und Version lesen: so gibt es eine klare
    // Meldung, auch wenn die Datei von einer neueren Version stammt.
    #[derive(Deserialize)]
    struct Kopf {
        format: String,
        version: u32,
    }
    let ganz = serde_json::from_str::<DateiEin>(text);
    let kopf = match &ganz {
        Ok(d) => Kopf {
            format: d.format.clone(),
            version: d.version,
        },
        Err(_) => serde_json::from_str(text)?,
    };
    if kopf.format != FORMAT_KENNUNG {
        return Err(LadeFehler::FalschesFormat(kopf.format));
    }
    if kopf.version > FORMAT_VERSION {
        return Err(LadeFehler::ZuNeu(kopf.version));
    }
    let mut datei = ganz?;
    // Pläne von früher: Haus-Symbole wissen noch nicht, dass sie einpolig sind
    for s in datei.projekt.symbole.values_mut() {
        s.einpolig_nachtragen();
    }
    let fehler = datei.projekt.pruefen();
    if !fehler.is_empty() {
        return Err(LadeFehler::Inhalt(fehler));
    }
    Ok(datei.projekt)
}

/// Projekt in eine Datei speichern.
pub fn speichern(projekt: &Projekt, pfad: impl AsRef<Path>) -> Result<(), LadeFehler> {
    sicher_schreiben(pfad, als_text(projekt))?;
    Ok(())
}

/// Projekt aus einer Datei laden.
pub fn laden(pfad: impl AsRef<Path>) -> Result<Projekt, LadeFehler> {
    aus_text(&std::fs::read_to_string(pfad)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Drehung, Lage, PinDef, Punkt, SymbolDef};

    fn beispiel() -> Projekt {
        let mut p = Projekt::neu("Schalter und Lampe");
        p.symbol_hinzufuegen(SymbolDef {
            name: "schliesser".into(),
            kennbuchstabe: "S".into(),
            art: ecad_core::SymbolArt::Schliesser,
            pins: vec![
                PinDef {
                    nummer: "13".into(),
                    name: String::new(),
                    position: Punkt::mm(-5, 0),
                    ..Default::default()
                },
                PinDef {
                    nummer: "14".into(),
                    name: "Ausgang".into(),
                    position: Punkt::mm(5, 0),
                    ..Default::default()
                },
            ],
            grafik: vec![ecad_core::Form::linie_mm(&[(-5.0, 0.0), (5.0, 0.0)])],
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        })
        .unwrap();
        let blatt = p.blatt_anlegen("Blatt 1");
        let mut lage = Lage::bei(Punkt::mm(20, 20));
        lage.drehung = Drehung::Grad90;
        p.bauteil_setzen(blatt, "schliesser", "-S1", lage).unwrap();
        p.leitung_ziehen(
            blatt,
            &[Punkt::mm(20, 15), Punkt::mm(20, 0), Punkt::mm(40, 0)],
        )
        .unwrap();
        p
    }

    #[test]
    fn speichern_und_laden_ergibt_dasselbe() {
        let p = beispiel();
        let text = als_text(&p);
        assert_eq!(aus_text(&text).unwrap(), p);
        // Zweimal speichern ergibt genau denselben Text (wichtig für Git).
        assert_eq!(als_text(&aus_text(&text).unwrap()), text);
    }

    #[test]
    fn datei_auf_platte() {
        let pfad = std::env::temp_dir().join(format!("ecad-test-{}.ecad", std::process::id()));
        let p = beispiel();
        speichern(&p, &pfad).unwrap();
        let geladen = laden(&pfad).unwrap();
        std::fs::remove_file(&pfad).unwrap();
        assert_eq!(geladen, p);
    }

    #[test]
    fn datei_ist_lesbar() {
        let text = als_text(&beispiel());
        assert!(text.starts_with("{\n  \"format\": \"elektrocad\",\n  \"version\": 1,"));
        assert!(text.contains("\"kennzeichen\": \"-S1\""));
        assert!(text.contains("\"drehung\": \"90\""));
        assert!(text.contains("\"x\": 20000000")); // 20 mm in nm
        assert!(!text.contains("gespiegelt")); // Standardwert wird weggelassen
    }

    #[test]
    fn falsche_dateien_werden_abgelehnt() {
        let fremd = r#"{"format":"anderes","version":1,"projekt":{}}"#;
        assert!(matches!(
            aus_text(fremd),
            Err(LadeFehler::FalschesFormat(_))
        ));
        let neu = r#"{"format":"elektrocad","version":99,"projekt":{}}"#;
        assert!(matches!(aus_text(neu), Err(LadeFehler::ZuNeu(99))));
        assert!(matches!(aus_text("kein json"), Err(LadeFehler::Json(_))));
    }

    #[test]
    fn alte_datei_ohne_rahmen_laedt() {
        // Dateien von vor dem Blattrahmen haben kein blattformat/schriftfeld.
        let mut wert: serde_json::Value = serde_json::from_str(&als_text(&beispiel())).unwrap();
        let projekt = wert["projekt"].as_object_mut().unwrap();
        projekt.remove("blattformat");
        projekt.remove("schriftfeld");
        projekt.remove("potenziale");
        let p = aus_text(&wert.to_string()).unwrap();
        assert_eq!(p.blattformat, ecad_core::Blattformat::a3_quer());
        assert_eq!(p.schriftfeld, ecad_core::Schriftfeld::default());
        // Ohne Potenziale: die üblichen (L1 … 24V-) werden ergänzt
        assert_eq!(p.potenziale, ecad_core::Potenzial::standard());
    }

    #[test]
    fn grundriss_und_stromlaufplan() {
        let mut p = beispiel();
        let mut s = p.symbole["schliesser"].clone();
        s.name = "ausschalter".into();
        s.pins.truncate(1);
        s.pins[0].nummer = "1".into();
        p.symbol_hinzufuegen(s.clone()).unwrap();
        (s.name, s.einpolig) = ("kontakt".into(), false);
        p.symbol_hinzufuegen(s).unwrap();
        let blatt = p.blaetter[0].id;
        let lage = Lage::bei(Punkt::mm(60, 20));
        p.bauteil_setzen(blatt, "ausschalter", "-S3", lage).unwrap();
        // Alte Datei: Die Angabe "einpolig" fehlt und wird beim Laden ergänzt
        let text = als_text(&p);
        assert!(text.contains("\"version\": 1,"));
        let mut wert: serde_json::Value = serde_json::from_str(&text).unwrap();
        let symbol = wert["projekt"]["symbole"]["ausschalter"].as_object_mut();
        assert_eq!(symbol.unwrap().remove("einpolig"), Some(true.into()));
        assert_eq!(aus_text(&wert.to_string()).unwrap(), p);
        // "-S3:1" in beiden Ansichten: das können erst Programme ab Version 2
        p.bauteil_setzen(blatt, "kontakt", "-S3", lage).unwrap();
        let text = als_text(&p);
        assert!(text.contains("\"version\": 2,"));
        assert_eq!(aus_text(&text).unwrap(), p);
    }

    #[test]
    fn wechsler_bleibt_fuer_alte_programme_lesbar() {
        // So kennt 1.0.0-beta.1 die Arten. Eine neue Art ließe den Plan scheitern.
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum AlteArt {
            Allgemein,
            Spule,
            Schliesser,
            Oeffner,
            Klemme,
            Unterbrechung,
        }
        let mut p = beispiel();
        let mut s = p.symbole["schliesser"].clone();
        (s.name, s.art) = ("wechsler".into(), ecad_core::SymbolArt::Wechsler);
        p.symbol_hinzufuegen(s).unwrap();
        let text = als_text(&p);
        assert!(text.contains("\"version\": 1,"));
        assert_eq!(aus_text(&text).unwrap(), p);
        assert_eq!(als_text(&aus_text(&text).unwrap()), text);
        let wert: serde_json::Value = serde_json::from_str(&text).unwrap();
        let symbole = &wert["projekt"]["symbole"];
        assert_eq!(symbole["wechsler"]["wechsler"], true);
        assert_eq!(symbole["schliesser"]["wechsler"], serde_json::Value::Null);
        for (name, s) in symbole.as_object().unwrap() {
            let art = s.get("art").cloned().unwrap_or("allgemein".into());
            assert!(serde_json::from_value::<AlteArt>(art).is_ok(), "{name}");
        }
        // Reihenfolge der Zeilen wie bisher (sonst zeigt Git alles als geändert)
        assert!(text.contains("\"art\": \"schliesser\",\n        \"pins\""));
    }

    #[test]
    fn schienen_werden_gespeichert() {
        let mut p = beispiel();
        let blatt = p.blaetter[0].id;
        p.schienen_satz_standard(blatt, ecad_core::SchienenSatz::Drehstrom)
            .unwrap();
        let text = als_text(&p);
        assert!(text.contains("\"potenzial\": \"L3\""));
        assert!(text.contains("\"art\": \"schutzleiter\""));
        assert_eq!(aus_text(&text).unwrap(), p);
    }

    #[test]
    fn widerspruechlicher_inhalt_wird_gemeldet() {
        let text = als_text(&beispiel()).replace("\"naechste_id\": 4", "\"naechste_id\": 2");
        match aus_text(&text) {
            Err(LadeFehler::Inhalt(f)) => assert!(!f.is_empty()),
            anders => panic!("Inhaltsfehler erwartet, bekam {anders:?}"),
        }
    }
}
