//! Befehle, die eine Plan-Datei ändern. Jeder Befehl lädt, prüft, ändert und
//! speichert. Bei einem Fehler bleibt die Datei unverändert.

use std::path::Path;

use ecad_core::Projekt;

pub(crate) fn laden(pfad: &Path) -> Result<Projekt, String> {
    ecad_format::laden(pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Speichern, aber nicht bei `--probe`.
pub(crate) fn speichern(projekt: &Projekt, pfad: &Path, probe: bool) -> Result<(), String> {
    if probe {
        return Ok(());
    }
    ecad_format::speichern(projekt, pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Zusatz hinter der Meldung bei `--probe`.
pub(crate) fn probe_text(probe: bool) -> &'static str {
    if probe {
        " (nur Probe, nichts gespeichert)"
    } else {
        ""
    }
}

/// Beispielplan anlegen. Überschreibt nie eine vorhandene Datei.
pub fn neu(pfad: &Path, probe: bool) -> Result<String, String> {
    if pfad.exists() {
        return Err(format!(
            "{} gibt es schon (wird nicht überschrieben)",
            pfad.display()
        ));
    }
    let (projekt, _) = ecad_lib::beispiel::schalter_lampe();
    speichern(&projekt, pfad, probe)?;
    Ok(format!(
        "Beispielplan angelegt: {} ({} Blätter){}\n",
        pfad.display(),
        projekt.blaetter.len(),
        probe_text(probe)
    ))
}

/// Anschlussnummer an einem Bauteil ändern: "-K1:13" → "23".
pub fn anschluss_nummer(
    pfad: &Path,
    anschluss: &str,
    neu: &str,
    probe: bool,
) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    let fehlt = || format!("Anschluss {anschluss} gibt es nicht (Beispiel: -K1:13)");
    let (kennzeichen, nr) = anschluss.rsplit_once(':').ok_or_else(fehlt)?;
    let (id, mut nummern, pin) = projekt
        .blaetter
        .iter()
        .flat_map(|b| &b.bauteile)
        .filter(|t| t.kennzeichen == kennzeichen)
        .find_map(|t| {
            let s = projekt.symbole.get(&t.symbol)?;
            let pin = s.pins.iter().find(|p| t.pin_nummer(p) == nr)?;
            Some((t.id, t.anschluesse.clone(), pin.nummer.clone()))
        })
        .ok_or_else(fehlt)?;
    nummern.insert(pin, neu.to_string());
    projekt
        .anschluesse_setzen(id, &nummern)
        .map_err(|e| e.to_string())?;
    speichern(&projekt, pfad, probe)?;
    Ok(format!(
        "{anschluss} → {kennzeichen}:{}{}\n",
        neu.trim(),
        probe_text(probe)
    ))
}

/// Wert am Bauteil setzen, z. B. "-R1" → "1k" (leer = entfernen).
pub fn wert(pfad: &Path, kennzeichen: &str, wert: &str, probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    projekt
        .geraet_wert_setzen(kennzeichen, wert)
        .map_err(|e| e.to_string())?;
    speichern(&projekt, pfad, probe)?;
    let text = match wert.trim() {
        "" => "Wert entfernt".into(),
        w => format!("Wert {w}"),
    };
    Ok(format!("{kennzeichen}: {text}{}\n", probe_text(probe)))
}

/// Kennzeichen ändern. Trifft alle Teile eines Geräts (Spule + Kontakte).
/// Bei einer Klemmenleiste ("-X1") werden auch die Klemmen "-X1:1" … umbenannt.
pub fn umbenennen(pfad: &Path, alt: &str, neu: &str, probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    if neu.trim().is_empty() {
        return Err("Neues Kennzeichen ist leer".into());
    }
    // Erst alle Ziele sammeln, dann ändern
    let ziele: Vec<(ecad_core::Id, String)> = projekt
        .blaetter
        .iter()
        .flat_map(|b| &b.bauteile)
        .filter_map(|t| {
            if t.kennzeichen == alt {
                Some((t.id, neu.to_string()))
            } else {
                // Klemme "-X1:3" gehört zur Leiste "-X1"
                let rest = t.kennzeichen.strip_prefix(alt)?.strip_prefix(':')?;
                Some((t.id, format!("{neu}:{rest}")))
            }
        })
        .collect();
    if ziele.is_empty() {
        return Err(format!("Kennzeichen {alt} gibt es im Plan nicht"));
    }
    for (id, k) in &ziele {
        projekt
            .kennzeichen_aendern(*id, k)
            .map_err(|e| format!("{alt} → {k}: {e}"))?;
    }
    speichern(&projekt, pfad, probe)?;
    Ok(format!(
        "{alt} → {neu}: {} Bauteil(e) geändert{}\n",
        ziele.len(),
        probe_text(probe)
    ))
}

/// KiCad-Symbole aus einer .kicad_sym-Datei oder einem .kicad_symdir-Ordner übernehmen.
/// Vorhandene Symbole mit gleichem Namen bleiben, wie sie sind.
pub fn kicad(pfad: &Path, quelle: &Path, probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    let import = ecad_io::kicad_sym::datei_importieren(quelle)?;
    let mut text = String::new();
    let (mut neu, mut da) = (0, 0);
    for s in import.symbole {
        let name = s.name.clone();
        if projekt.symbole.contains_key(&name) {
            da += 1;
            continue;
        }
        projekt.symbol_hinzufuegen(s).map_err(|e| e.to_string())?;
        text.push_str(&format!("  + {name}\n"));
        neu += 1;
    }
    for h in &import.hinweise {
        text.push_str(&format!("  Hinweis: {h}\n"));
    }
    if neu > 0 {
        speichern(&projekt, pfad, probe)?;
    }
    text.push_str(&format!(
        "{neu} Symbol(e) übernommen, {da} schon vorhanden{}.\n\
         Lizenz: {} (bei Weitergabe Quelle nennen)\n",
        probe_text(probe),
        ecad_io::kicad_sym::KICAD_LIZENZ
    ));
    Ok(text)
}

/// Datei laden und sauber neu schreiben (gleiche Einrückung, sortiert).
pub fn formatieren(pfad: &Path, probe: bool) -> Result<String, String> {
    let vorher = std::fs::read_to_string(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let projekt = laden(pfad)?;
    let nachher = ecad_format::als_text(&projekt);
    if vorher == nachher {
        return Ok(format!(
            "{}: schon sauber, nichts geändert\n",
            pfad.display()
        ));
    }
    if !probe {
        ecad_format::sicher_schreiben(pfad, nachher)
            .map_err(|e| format!("{}: {e}", pfad.display()))?;
    }
    Ok(format!(
        "{}: neu geschrieben{}\n",
        pfad.display(),
        probe_text(probe)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eigener leerer Test-Ordner pro Test.
    fn ordner(name: &str) -> std::path::PathBuf {
        let o = std::env::temp_dir().join(format!("ecad-cli-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).unwrap();
        o
    }

    #[test]
    fn neu_ueberschreibt_nicht() {
        let datei = ordner("neu").join("plan.json");
        neu(&datei, false).unwrap();
        assert!(neu(&datei, false).is_err());
        assert_eq!(laden(&datei).unwrap().blaetter.len(), 3);
    }

    #[test]
    fn umbenennen_geraet_und_leiste() {
        let datei = ordner("umbenennen").join("plan.json");
        neu(&datei, false).unwrap();
        let text = umbenennen(&datei, "-K1", "-K5", false).unwrap();
        assert!(text.contains("3 Bauteil(e)"), "{text}");
        umbenennen(&datei, "-X1", "-X7", false).unwrap();
        let p = laden(&datei).unwrap();
        let alle: Vec<&str> = p
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .map(|t| t.kennzeichen.as_str())
            .collect();
        assert!(alle.contains(&"-K5") && !alle.contains(&"-K1"));
        assert!(alle.contains(&"-X7:2") && !alle.contains(&"-X1:2"));
        // -K5 nach -S1 ginge nur, wenn die Pins frei sind: -S1 hat 13/14 wie -K5
        assert!(umbenennen(&datei, "-K5", "-S1", false).is_err());
        assert!(umbenennen(&datei, "-Q99", "-Q1", false).is_err());
    }

    #[test]
    fn wert_steht_an_der_spule_und_in_der_stueckliste() {
        let datei = ordner("wert").join("plan.json");
        neu(&datei, false).unwrap();
        let text = wert(&datei, "-K1", " 24 V ", false).unwrap();
        assert_eq!(text, "-K1: Wert 24 V\n");
        let p = laden(&datei).unwrap();
        let mit: Vec<&str> = p
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.wert() == Some("24 V"))
            .map(|t| t.symbol.as_str())
            .collect();
        assert_eq!(mit, ["spule"]);
        assert!(crate::berichte::stueckliste(&p).0.contains(" 24 V "));
        assert!(wert(&datei, "-K1", "", false).unwrap().contains("entfernt"));
        assert!(wert(&datei, "-Q99", "1k", false).is_err());
        assert!(wert(&datei, "-X1:1", "1k", false).is_err(), "Klemme");
    }

    #[test]
    fn kicad_import_und_formatieren() {
        let o = ordner("kicad");
        let datei = o.join("plan.json");
        neu(&datei, false).unwrap();
        // Eigenes kleines Testsymbol, nichts aus KiCad kopiert
        let sym = o.join("Test.kicad_sym");
        std::fs::write(
            &sym,
            r#"(kicad_symbol_lib (version 20241209) (generator "test")
  (symbol "Teil" (property "Reference" "R" (at 0 0 0))
    (symbol "Teil_0_1" (rectangle (start -1.27 2.54) (end 1.27 -2.54)))
    (symbol "Teil_1_1"
      (pin passive line (at 0 5.08 270) (length 2.54) (name "~") (number "1"))
      (pin passive line (at 0 -5.08 90) (length 2.54) (name "~") (number "2")))))"#,
        )
        .unwrap();
        let text = kicad(&datei, &sym, false).unwrap();
        assert!(text.contains("+ Test:Teil"), "{text}");
        let text = kicad(&datei, &sym, false).unwrap();
        assert!(text.contains("0 Symbol(e) übernommen, 1 schon"), "{text}");
        assert!(laden(&datei).unwrap().symbole.contains_key("Test:Teil"));
        assert!(formatieren(&datei, false).unwrap().contains("schon sauber"));
    }
}
