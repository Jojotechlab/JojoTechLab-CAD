//! Modul Haus: einfache Schaltpläne und Hausinstallation (Orientierung: DIN 18015).
//!
//! Hinweis: Nur ein Hilfsmittel. Arbeiten an der Hausinstallation darf nur ein
//! eingetragener Elektro-Installateur ausführen; Pläne prüft eine Elektrofachkraft.

pub mod ausdrucke;
pub mod bastel;
pub mod entwurf;
pub mod nennstrom;
pub mod pruefregeln;
pub mod raeume;
pub mod stromlaufplan;
pub mod symbole;
mod tabelle;
pub mod verknuepfung;
pub mod verteiler;

use ecad_core::{Fehler, Id, Lage, Projekt, Punkt, Stromkreis};
pub use stromlaufplan::STROMLAUFPLAN;
pub use symbole::{PALETTE, installationssymbole};

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Symbol ohne Anschlussnummern zeichnen? (Im Grundriss sind die Symbole einpolig,
/// Nummern wirken dort unruhig; Bastel-Symbole außer Transistoren.)
pub fn ohne_anschlussnummern(symbol: &str) -> bool {
    PALETTE.iter().any(|(n, _)| *n == symbol) || bastel::ohne_nummern(symbol)
}

/// Alle eigenen Symbole des Moduls: Grundriss, Stromlaufplan, Bastel.
pub fn haussymbole() -> Vec<ecad_core::SymbolDef> {
    let mut alle = installationssymbole();
    alle.extend(stromlaufplan::stromlaufplan_symbole());
    alle.extend(bastel::bastelsymbole());
    alle
}

/// Alle Haus-Symbole ins Projekt holen (vorhandene Namen bleiben unverändert).
pub fn symbole_hinzufuegen(projekt: &mut Projekt) {
    for s in haussymbole() {
        if !projekt.symbole.contains_key(&s.name) {
            // Name ist frei, daher kann das nicht fehlschlagen
            let _ = projekt.symbol_hinzufuegen(s);
        }
    }
}

/// Beispielblatt "Installation Wohnzimmer": Verteiler, Abzweigdose,
/// Schalter, Leuchte, Steckdosen, Herd. Gibt die Blatt-Id zurück.
pub fn beispiel_blatt(projekt: &mut Projekt) -> Result<Id, Fehler> {
    symbole_hinzufuegen(projekt);
    let b = projekt.blatt_anlegen("Installation Wohnzimmer");
    let setzen = |p: &mut Projekt, symbol: &str, x: i64, y: i64| -> Result<Id, Fehler> {
        let kb = p.symbole[symbol].kennbuchstabe.clone();
        let bmk = p.naechstes_kennzeichen(&kb);
        p.bauteil_setzen(b, symbol, bmk, Lage::bei(Punkt::mm(x, y)))
    };
    setzen(projekt, "verteiler", 60, 40)?;
    setzen(projekt, "abzweigdose", 60, 80)?;
    let schalter = setzen(projekt, "ausschalter", 100, 90)?;
    let leuchte = setzen(projekt, "leuchte", 30, 90)?;
    let steckdose = setzen(projekt, "steckdose", 60, 110)?;
    let fenster = setzen(projekt, "steckdose_2fach", 20, 60)?;
    let herd = setzen(projekt, "herd", 140, 60)?;
    let leitungen: [&[(i64, i64)]; 6] = [
        &[(60, 45), (60, 75)],
        &[(65, 80), (100, 80), (100, 85)],
        &[(55, 80), (30, 80), (30, 85)],
        &[(60, 85), (60, 105)],
        &[(65, 45), (65, 50), (140, 50), (140, 55)],
        &[(55, 45), (55, 50), (20, 50), (20, 55)],
    ];
    for l in leitungen {
        let punkte: Vec<Punkt> = l.iter().map(|&(x, y)| Punkt::mm(x, y)).collect();
        projekt.leitung_ziehen(b, &punkte)?;
    }
    // Grundriss im Maßstab 1:50: Wohnzimmer und Küche
    if let Some(bl) = projekt.blaetter.iter_mut().find(|x| x.id == b) {
        bl.massstab = Some(50);
    }
    projekt.raum_anlegen(b, "Wohnzimmer", Punkt::mm(15, 30), Punkt::mm(120, 125))?;
    projekt.raum_anlegen(b, "Küche", Punkt::mm(120, 30), Punkt::mm(175, 125))?;
    // Stromkreise (Beispielwerte, keine Auslegung!)
    let kreis =
        |name: &str, bez: &str, schutz: &str, rcd: &str, leitung: &str, raum: &str| Stromkreis {
            name: name.into(),
            bezeichnung: bez.into(),
            schutz: schutz.into(),
            rcd: rcd.into(),
            leitung: leitung.into(),
            raum: raum.into(),
            ..Stromkreis::default()
        };
    for k in [
        kreis(
            "F1",
            "Licht + Steckdose",
            "B16",
            "-Q1 30 mA",
            "NYM-J 3×1,5",
            "Wohnzimmer",
        ),
        kreis(
            "F2",
            "Steckdose Fenster",
            "B16",
            "-Q1 30 mA",
            "NYM-J 3×1,5",
            "Wohnzimmer",
        ),
        kreis("F3", "Herd", "B16", "", "NYM-J 5×2,5", "Küche"),
    ] {
        if projekt.stromkreis(&k.name).is_none() {
            projekt.stromkreis_anlegen(k)?;
        }
    }
    let ids = [
        (schalter, "F1"),
        (leuchte, "F1"),
        (steckdose, "F1"),
        (fenster, "F2"),
        (herd, "F3"),
    ];
    for (id, f) in ids {
        projekt.stromkreis_zuordnen(id, Some(f))?;
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_ist_gesetzt() {
        assert_eq!(NAME, "modul-haus");
    }

    #[test]
    fn beispiel_ist_verbunden() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        let b = beispiel_blatt(&mut p).unwrap();
        assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
        let netze = ecad_core::netzliste(&p, b).unwrap();
        assert!(netze.offene_pins.is_empty(), "{}", netze.als_text());
        // Abzweigdose verbindet Verteiler, Schalter, Leuchte, Steckdose
        let dose = netze.netz_von("-UV1", "2").unwrap();
        assert_eq!(dose.anschluesse.len(), 8, "{}", netze.als_text());
        assert!(dose.anschluesse.iter().any(|a| a.kennzeichen == "-S3"));
        assert!(dose.anschluesse.iter().any(|a| a.kennzeichen == "-E2"));
        assert_eq!(netze.netze.len(), 3);
        // Kennzeichen kollidieren nicht mit der Klemmenleiste -X1
        let alle: Vec<&str> = p.blaetter[3]
            .bauteile
            .iter()
            .map(|t| t.kennzeichen.as_str())
            .collect();
        assert_eq!(alle, ["-UV1", "-X2", "-S3", "-E2", "-X3", "-X4", "-E3"]);
        // Symbole zweimal holen legt nichts doppelt an
        let anzahl = p.symbole.len();
        symbole_hinzufuegen(&mut p);
        assert_eq!(p.symbole.len(), anzahl);
    }
}
