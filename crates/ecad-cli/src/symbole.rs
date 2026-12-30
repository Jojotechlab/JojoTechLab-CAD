//! Eingebaute Symbole aller Module, und alte Symbole im Plan erneuern.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use ecad_core::{Projekt, SymbolDef};

use crate::aendern::{laden, probe_text, speichern};

/// Alle eingebauten Symbole nach Name: Grund, Schaltschrank, Haus, Basteln.
pub fn eingebaut() -> &'static BTreeMap<String, SymbolDef> {
    static ALLE: OnceLock<BTreeMap<String, SymbolDef>> = OnceLock::new();
    ALLE.get_or_init(|| {
        let mut p = Projekt::neu("");
        modul_schrank::symbole_hinzufuegen(&mut p);
        modul_haus::symbole_hinzufuegen(&mut p);
        p.symbole
    })
}

/// Alte Symbole im Plan durch die eingebauten ersetzen, Leitungen gehen mit.
/// `namen` leer = alle, die noch die gleichen Anschlüsse haben.
pub fn erneuern(pfad: &Path, namen: &[&str], probe: bool) -> Result<String, String> {
    let mut p = laden(pfad)?;
    let alt = p.symbole_vergleichen(|n| eingebaut().get(n));
    for n in namen {
        if !p.symbole.contains_key(*n) {
            return Err(format!("Symbol {n} gibt es im Plan nicht"));
        }
        if !eingebaut().contains_key(*n) {
            return Err(format!("{n} ist kein eingebautes Symbol"));
        }
    }
    let (mut neu, mut bleibt) = (String::new(), String::new());
    for u in alt {
        let zeile = |ende: &str| format!("  {}: {}{ende}\n", u.symbol, u.text());
        let gemeint = if namen.is_empty() {
            u.gleiche_anschluesse()
        } else {
            namen.contains(&u.symbol.as_str())
        };
        if !gemeint {
            // Nach Namen gefragt: Die anderen interessieren gerade nicht
            if namen.is_empty() {
                bleibt += &zeile(" (andere Anschlüsse, nur mit Namen)");
            }
            continue;
        }
        match p.symbol_erneuern(eingebaut()[&u.symbol].clone()) {
            Ok(0) => neu += &zeile(", nicht benutzt"),
            Ok(1) => neu += &zeile(", 1 Bauteil"),
            Ok(anzahl) => neu += &zeile(&format!(", {anzahl} Bauteile")),
            Err(e) => bleibt += &format!("  {e}\n"),
        }
    }
    if neu.is_empty() && bleibt.is_empty() {
        return Ok("Die Symbole im Plan sind schon aktuell\n".into());
    }
    let mut text = String::new();
    if !neu.is_empty() {
        speichern(&p, pfad, probe)?;
        text = format!("Erneuert{}:\n{neu}", probe_text(probe));
    }
    if !bleibt.is_empty() {
        text += &format!("Nicht erneuert:\n{bleibt}");
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Lage, Punkt};

    #[test]
    fn gleicher_name_ist_gleiches_symbol() {
        let alle = ecad_lib::grundsymbole()
            .into_iter()
            .chain(modul_schrank::schranksymbole())
            .chain(modul_haus::haussymbole());
        for mut s in alle {
            s.einpolig_nachtragen();
            assert_eq!(eingebaut()[&s.name], s);
        }
    }

    #[test]
    fn alte_symbole_im_plan() {
        let pfad = std::env::temp_dir().join(format!("ecad-erneuern-{}.json", std::process::id()));
        let mut p = Projekt::neu("Alt");
        for name in ["oeffner", "spule", "lampe"] {
            p.symbol_hinzufuegen(eingebaut()[name].clone()).unwrap();
        }
        let aktuell = p.clone();
        // Alter Plan: andere Zeichnung, und eine Lampe mit ganz anderen Anschlüssen
        p.symbole.get_mut("oeffner").unwrap().grafik.clear();
        let lampe = p.symbole.get_mut("lampe").unwrap();
        lampe.pins[0].nummer = "L".into();
        let b = p.blatt_anlegen("1");
        for (k, x) in [("-S1", 50), ("-S2", 80)] {
            let lage = Lage::bei(Punkt::mm(x, 50));
            p.bauteil_setzen(b, "oeffner", k, lage).unwrap();
        }
        ecad_format::speichern(&p, &pfad).unwrap();
        // Probe ändert nichts
        let probe = erneuern(&pfad, &[], true).unwrap();
        assert!(probe.contains("nur Probe"), "{probe}");
        assert_eq!(ecad_format::laden(&pfad).unwrap(), p);
        let text = erneuern(&pfad, &[], false).unwrap();
        assert!(
            text.contains("oeffner: neue Zeichnung, 2 Bauteile"),
            "{text}"
        );
        assert!(
            text.contains("lampe: Anschluss X1 neu, Anschluss L fehlt"),
            "{text}"
        );
        assert!(!text.contains("spule"), "{text}");
        // Mit Namen auch die Lampe: Sie steht nirgends im Plan
        let text = erneuern(&pfad, &["lampe"], false).unwrap();
        assert!(text.contains("lampe") && !text.contains("Nicht"), "{text}");
        assert_eq!(ecad_format::laden(&pfad).unwrap().symbole, aktuell.symbole);
        let text = erneuern(&pfad, &[], false).unwrap();
        assert!(text.contains("schon aktuell"), "{text}");
        assert!(erneuern(&pfad, &["gibtsnicht"], false).is_err());
        let _ = std::fs::remove_file(pfad);
    }
}
