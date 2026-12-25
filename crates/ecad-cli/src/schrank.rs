//! Befehle für das Modul Schaltschrank: Betriebsmittel (BMK), Nummerieren.

use std::path::Path;

use crate::aendern::probe_text;
use ecad_core::Projekt;
use modul_schrank::bmk;
use serde_json::{Value, json};

/// Betriebsmittel-Übersicht: ein Gerät pro Zeile, mit Aufgabe laut Kennbuchstabe.
pub fn betriebsmittel(projekt: &Projekt) -> (String, Value) {
    let liste = bmk::uebersicht(projekt);
    let mut text = format!(
        "{:<16} {:<22} {:>5}  {:<10} Symbole\n",
        "Kennzeichen", "Aufgabe", "Teile", "Blätter"
    );
    let mut zeilen = Vec::new();
    for g in &liste {
        let blaetter: Vec<String> = g.blaetter.iter().map(usize::to_string).collect();
        let vorschlag = g
            .vorschlag
            .as_ref()
            .map(|v| format!("  (Symbol schlägt {v} vor)"))
            .unwrap_or_default();
        text.push_str(&format!(
            "{:<16} {:<22} {:>5}  {:<10} {}{vorschlag}\n",
            g.kennzeichen,
            if g.aufgabe.is_empty() {
                "?"
            } else {
                &g.aufgabe
            },
            g.teile,
            blaetter.join(","),
            g.symbole.join(", "),
        ));
        zeilen.push(json!({
            "kennzeichen": g.kennzeichen,
            "aufgabe": g.aufgabe,
            "teile": g.teile,
            "blaetter": g.blaetter,
            "symbole": g.symbole,
            "vorschlag": g.vorschlag,
        }));
    }
    text.push_str(&format!("\n{} Geräte.\n", liste.len()));
    (text, json!({ "geraete": zeilen }))
}

/// Liste der Kennbuchstaben (IEC 81346-2, Hauptklassen).
pub fn kennbuchstaben() -> (String, Value) {
    let mut text = String::from("Kennbuchstaben (Hauptklassen nach IEC 81346-2)\n");
    let mut liste = Vec::new();
    for (b, aufgabe, beispiele) in bmk::KENNBUCHSTABEN {
        text.push_str(&format!("  {b}  {aufgabe:<20} z. B. {beispiele}\n"));
        liste.push(
            json!({ "buchstabe": b.to_string(), "aufgabe": aufgabe, "beispiele": beispiele }),
        );
    }
    (text, json!({ "kennbuchstaben": liste }))
}

/// Klemmenplan: je Leiste Klemme, Art, Ziel innen/außen, Brücke, Ort.
pub fn klemmenplan(projekt: &Projekt) -> (String, Value) {
    use modul_schrank::klemmen;
    let plan = klemmen::klemmenplan(projekt);
    let mut text = String::new();
    let mut leisten = Vec::new();
    for l in &plan {
        // Aufbau wie der Klemmenplan der IHK-Prüfung: Ziel | Funktion | Klemme | Brücke | Ziel
        text.push_str(&format!("Reihenklemme {}\n", l.name));
        text.push_str(&format!(
            "  {:<22} {:<18} {:<7} {:<6} {:<22} {:<9} Ort\n",
            "Ziel (innen)", "Funktion", "Klemme", "Brücke", "Ziel (außen)", "Art"
        ));
        let zeichen = klemmen::bruecken_zeichen(&l.klemmen);
        let mut zeilen = Vec::new();
        for (k, bruecke) in l.klemmen.iter().zip(zeichen) {
            let liste = |z: &[String]| {
                if z.is_empty() {
                    "(offen)".to_string()
                } else {
                    z.join(", ")
                }
            };
            text.push_str(&format!(
                "  {:<22} {:<18} {:<7} {:<6} {:<22} {:<9} {}\n",
                liste(&k.innen),
                k.funktion,
                k.nummer,
                bruecke,
                liste(&k.aussen),
                k.art.name(),
                k.verweis
            ));
            zeilen.push(json!({
                "nummer": k.nummer, "art": k.art.name(), "innen": k.innen, "funktion": k.funktion,
                "aussen": k.aussen, "bruecke": k.bruecke, "ort": k.verweis,
            }));
        }
        for h in &l.hinweise {
            text.push_str(&format!("  Hinweis: {h}\n"));
        }
        leisten.push(json!({ "leiste": l.name, "klemmen": zeilen, "hinweise": l.hinweise }));
    }
    if plan.is_empty() {
        text.push_str("Keine Klemmen im Plan.\n");
    } else {
        text.push_str("Annahme: Anschluss 1 = innen (Schrank), Anschluss 2 = außen (Feld).\n");
    }
    (text, json!({ "leisten": leisten }))
}

/// Funktionstext einer Klemme setzen ("" = wieder Vorschlag aus dem Plan).
pub fn klemme_funktion(
    pfad: &Path,
    klemme: &str,
    text: &str,
    probe: bool,
) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    let id = projekt
        .bauteil(klemme)
        .map(|t| t.id)
        .ok_or_else(|| format!("Klemme {klemme} gibt es nicht"))?;
    projekt
        .funktion_setzen(id, text)
        .map_err(|e| e.to_string())?;
    if !probe {
        speichern(&projekt, pfad)?;
    }
    let zusatz = probe_text(probe);
    Ok(if text.trim().is_empty() {
        format!("{klemme}: Funktion wieder automatisch{zusatz}.\n")
    } else {
        format!("{klemme}: Funktion \"{}\"{zusatz}.\n", text.trim())
    })
}

/// Kabelplan: Kabelübersicht und Aderliste je Kabel.
pub fn kabelplan(projekt: &Projekt) -> (String, Value) {
    use modul_schrank::kabel;
    let mut text = String::new();
    let mut liste = Vec::new();
    let netze = ecad_core::alle_netzlisten(projekt);
    let plan = kabel::Aderplan::neu(projekt, &netze);
    for k in &projekt.kabel {
        let a = plan.adern(k);
        let gesamt = k
            .aufbau()
            .map(|x| x.adern.to_string())
            .unwrap_or("?".into());
        text.push_str(&format!(
            "{}  {}  {} → {}  {}  ({} von {} Adern belegt)\n",
            k.kennzeichen, k.typ, k.von, k.nach, k.laenge, a.belegt, gesamt
        ));
        let mut adern = Vec::new();
        for ader in &a.adern {
            let von = if ader.von.is_empty() {
                "Reserve"
            } else {
                &ader.von
            };
            text.push_str(&format!(
                "  {:<5} {:<14} {}\n",
                ader.kennung, von, ader.nach
            ));
            adern.push(json!({ "ader": ader.kennung, "von": ader.von, "nach": ader.nach }));
        }
        for (_, b) in &a.befunde {
            text.push_str(&format!("  Hinweis: {b}\n"));
        }
        liste.push(json!({
            "kennzeichen": k.kennzeichen, "typ": k.typ, "von": k.von, "nach": k.nach,
            "laenge": k.laenge, "belegt": a.belegt, "adern": adern,
            "befunde": a.befunde.iter().map(|(_, t)| t).collect::<Vec<_>>(),
        }));
    }
    if projekt.kabel.is_empty() {
        text.push_str("Keine Kabel im Plan (anlegen mit: ecad kabel-neu).\n");
    }
    (text, json!({ "kabel": liste }))
}

/// Kabel anlegen: `ecad kabel-neu plan.json -W1 "ÖLFLEX 4G1,5" -X5 -M2 [länge]`.
pub fn kabel_neu(pfad: &Path, w: &[&str], probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    let kabel = ecad_core::Kabel {
        kennzeichen: w[0].to_string(),
        typ: w[1].to_string(),
        von: w[2].to_string(),
        nach: w[3].to_string(),
        laenge: w.get(4).map(|s| s.to_string()).unwrap_or_default(),
    };
    modul_schrank::kabel::anlegen(&mut projekt, kabel.clone()).map_err(|e| e.to_string())?;
    let a = modul_schrank::kabel::adern(&projekt, &kabel);
    if !probe {
        speichern(&projekt, pfad)?;
    }
    let mut text = format!(
        "Kabel {} angelegt, {} Adern belegt{}.\n",
        kabel.kennzeichen,
        a.belegt,
        probe_text(probe)
    );
    for (_, b) in a.befunde {
        text.push_str(&format!("Hinweis: {b}\n"));
    }
    Ok(text)
}

/// Kabel löschen.
pub fn kabel_loeschen(pfad: &Path, kennzeichen: &str, probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    modul_schrank::kabel::loeschen(&mut projekt, kennzeichen).map_err(|e| e.to_string())?;
    if !probe {
        speichern(&projekt, pfad)?;
    }
    Ok(format!(
        "Kabel {kennzeichen} gelöscht{}.\n",
        probe_text(probe)
    ))
}

/// Verdrahtungsliste: ein Eintrag je Netz mit Nummer, Anschlüssen, Querschnitt, Farbe.
pub fn verdrahtung(projekt: &Projekt) -> (String, Value) {
    use modul_schrank::leitungen;
    let liste = leitungen::verdrahtungsliste(projekt);
    let mut text = format!(
        "{:<6} {:<8} {:<6} {:<5} Anschlüsse\n",
        "Blatt", "Nummer", "mm²", "Farbe"
    );
    let mut zeilen = Vec::new();
    for v in &liste {
        text.push_str(&format!(
            "{:<6} {:<8} {:<6} {:<5} {}\n",
            v.blatt,
            v.nummer,
            v.querschnitt,
            v.farbe,
            v.anschluesse.join(" / ")
        ));
        zeilen.push(json!({
            "blatt": v.blatt, "nummer": v.nummer, "anschluesse": v.anschluesse,
            "querschnitt": v.querschnitt, "farbe": v.farbe,
        }));
    }
    for (b, t) in leitungen::pruefen(projekt) {
        text.push_str(&format!("Warnung Blatt {b}: {t}\n"));
    }
    (text, json!({ "verbindungen": zeilen }))
}

/// Verbindungsnummern vergeben (nur leere) und fehlende Farben vorschlagen.
pub fn leitungen_beschriften(pfad: &Path, probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    let n = modul_schrank::leitungen::nummerieren(&mut projekt, false);
    let f = modul_schrank::leitungen::farben_setzen(&mut projekt);
    if !probe && n + f > 0 {
        speichern(&projekt, pfad)?;
    }
    Ok(format!(
        "{n} Nummern und {f} Farben vergeben{}.\n",
        probe_text(probe)
    ))
}

fn laden(pfad: &Path) -> Result<Projekt, String> {
    ecad_format::laden(pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

fn speichern(projekt: &Projekt, pfad: &Path) -> Result<(), String> {
    ecad_format::speichern(projekt, pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Plan als Text: "-K5 → -K1" je Zeile.
fn plan_text(plan: &[bmk::Umbenennung]) -> String {
    plan.iter()
        .map(|u| format!("  {:<14} → {}\n", u.alt, u.neu))
        .collect()
}

/// Plan prüfen und (wenn `probe` false ist) speichern.
fn ausfuehren(
    mut projekt: Projekt,
    pfad: &Path,
    plan: Vec<bmk::Umbenennung>,
    probe: bool,
) -> Result<String, String> {
    if plan.is_empty() {
        return Ok("Nichts zu ändern.\n".into());
    }
    let konflikte = bmk::plan_konflikte(&projekt, &plan);
    if !konflikte.is_empty() {
        return Err(format!(
            "Abgebrochen, Anschlüsse wären doppelt: {}",
            konflikte.join(", ")
        ));
    }
    let mut text = plan_text(&plan);
    if probe {
        text.push_str(&format!(
            "{} Änderungen (nur Probe, nichts gespeichert).\n",
            plan.len()
        ));
    } else {
        bmk::anwenden(&mut projekt, &plan);
        speichern(&projekt, pfad)?;
        text.push_str(&format!("{} Bauteil(e) umbenannt.\n", plan.len()));
    }
    Ok(text)
}

/// Alle Geräte in Lese-Reihenfolge neu durchzählen.
pub fn nummerieren(pfad: &Path, probe: bool) -> Result<String, String> {
    let projekt = laden(pfad)?;
    let plan = bmk::nummerieren_plan(&projekt);
    ausfuehren(projekt, pfad, plan, probe)
}

/// Anlage (=) und Ort (+) für alle Bauteile eines Blatts setzen.
/// `blatt` ist die Blattnummer ab 1. "-" als Text = diesen Teil entfernen.
pub fn anlage_ort(
    pfad: &Path,
    blatt: &str,
    anlage: &str,
    ort: &str,
    probe: bool,
) -> Result<String, String> {
    let projekt = laden(pfad)?;
    let nr: usize = blatt
        .parse()
        .map_err(|_| format!("Blattnummer \"{blatt}\" ist keine Zahl"))?;
    let id = projekt
        .blaetter
        .get(nr.wrapping_sub(1))
        .map(|b| b.id)
        .ok_or_else(|| format!("Blatt {nr} gibt es nicht"))?;
    let leer = |t: &'_ str| if t == "-" { "" } else { t }.to_string();
    let plan = bmk::anlage_ort_plan(&projekt, id, &leer(anlage), &leer(ort))
        .map_err(|e| format!("Anlage/Ort: {e}"))?;
    ausfuehren(projekt, pfad, plan, probe)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datei(name: &str) -> std::path::PathBuf {
        let o = std::env::temp_dir().join(format!("ecad-schrank-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        let d = o.join("plan.json");
        let _ = std::fs::remove_file(&d);
        d
    }

    #[test]
    fn betriebsmittel_und_kennbuchstaben() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let (text, wert) = betriebsmittel(&p);
        assert!(text.contains("-K1"), "{text}");
        assert!(text.contains("Signale verarbeiten"), "{text}");
        assert!(wert["geraete"].as_array().unwrap().len() > 3);
        let (text, _) = kennbuchstaben();
        assert!(text.contains("  Q  Energie schalten"), "{text}");
    }

    #[test]
    fn klemme_funktion_setzen() {
        let d = datei("funktion");
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        speichern(&p, &d).unwrap();
        klemme_funktion(&d, "-X1:2", "Lüfter", false).unwrap();
        let (text, _) = klemmenplan(&laden(&d).unwrap());
        assert!(text.contains("Lüfter"), "{text}");
        assert!(klemme_funktion(&d, "-X9:1", "x", false).is_err());
    }

    #[test]
    fn klemmenplan_bericht() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let (text, wert) = klemmenplan(&p);
        assert!(text.starts_with("Reihenklemme -X1\n"), "{text}");
        assert!(text.contains("-M1:U1"), "{text}");
        assert_eq!(wert["leisten"][0]["klemmen"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn kabel_anlegen_und_plan() {
        let d = datei("kabel");
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_schrank::beispiel_blatt(&mut p).unwrap();
        speichern(&p, &d).unwrap();
        let (text, wert) = kabelplan(&laden(&d).unwrap());
        assert!(text.contains("4 von 4 Adern"), "{text}");
        assert_eq!(wert["kabel"][0]["adern"].as_array().unwrap().len(), 4);
        // Zweites Kabel: Klemmen -X1 (Blatt 3) zum Motor -M1
        let aus = kabel_neu(&d, &["-W2", "4G2,5", "-X1", "-M1", "5 m"], false).unwrap();
        assert!(aus.contains("4 Adern belegt"), "{aus}");
        assert!(kabel_neu(&d, &["-W2", "4G2,5", "-X1", "-M1"], false).is_err());
        kabel_loeschen(&d, "-W2", false).unwrap();
        assert!(kabel_loeschen(&d, "-W2", false).is_err());
    }

    #[test]
    fn leitungen_beschriften_und_liste() {
        let d = datei("leitungen");
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_schrank::beispiel_blatt(&mut p).unwrap();
        speichern(&p, &d).unwrap();
        assert!(leitungen_beschriften(&d, true).unwrap().contains("Probe"));
        let aus = leitungen_beschriften(&d, false).unwrap();
        assert!(!aus.starts_with("0 Nummern"), "{aus}");
        let (text, wert) = verdrahtung(&laden(&d).unwrap());
        assert!(text.contains("GNYE"), "{text}");
        assert!(!wert["verbindungen"].as_array().unwrap().is_empty());
        assert!(
            leitungen_beschriften(&d, false)
                .unwrap()
                .starts_with("0 Nummern und 0 Farben")
        );
    }

    #[test]
    fn nummerieren_probe_und_echt() {
        let d = datei("nr");
        let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
        // Schütz -K1 heißt jetzt -K7 → Nummerieren macht wieder -K1
        let plan: Vec<_> = p
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.kennzeichen == "-K1")
            .map(|t| bmk::Umbenennung {
                bauteil: t.id,
                alt: "-K1".into(),
                neu: "-K7".into(),
            })
            .collect();
        bmk::anwenden(&mut p, &plan);
        let _ = b;
        speichern(&p, &d).unwrap();
        let probe = nummerieren(&d, true).unwrap();
        assert!(probe.contains("-K7") && probe.contains("Probe"), "{probe}");
        assert!(laden(&d).unwrap().bauteil("-K7").is_some());
        let echt = nummerieren(&d, false).unwrap();
        assert!(echt.contains("umbenannt"), "{echt}");
        let p = laden(&d).unwrap();
        assert!(p.bauteil("-K7").is_none() && p.bauteil("-K1").is_some());
        assert_eq!(nummerieren(&d, false).unwrap(), "Nichts zu ändern.\n");
    }

    #[test]
    fn anlage_ort_setzen() {
        let d = datei("ort");
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        speichern(&p, &d).unwrap();
        anlage_ort(&d, "1", "A1", "S1", false).unwrap();
        let p = laden(&d).unwrap();
        assert!(p.blaetter[0].bauteile[0].kennzeichen.starts_with("=A1+S1-"));
        anlage_ort(&d, "1", "-", "-", false).unwrap();
        let p = laden(&d).unwrap();
        assert!(p.blaetter[0].bauteile[0].kennzeichen.starts_with('-'));
        assert!(anlage_ort(&d, "99", "A1", "", false).is_err());
        assert!(anlage_ort(&d, "x", "A1", "", false).is_err());
    }
}
