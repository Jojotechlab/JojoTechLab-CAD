//! Modul Schaltschrank: Stromlaufpläne, Kennzeichnung (IEC 81346), Klemmen- und Kabelplan, Querverweise.

pub mod aufbau;
pub mod aufbau_bearbeiten;
pub mod bausteine;
pub mod bmk;
pub mod einlesen;
pub mod etiketten;
pub mod kabel;
pub mod katalog;
pub mod klemmen;
pub mod leitungen;
pub mod motorschutz;
pub mod querverweise;
pub mod regeln;
pub mod simulation;
pub mod sps;
pub mod symbole;

use ecad_core::{Fehler, Id, Laenge, Lage, Projekt, Punkt, SchienenSatz};
pub use symbole::{HAUPTSTROM, STEUERUNG, schranksymbole};

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Grund- und Schaltschrank-Symbole ins Projekt holen (vorhandene Namen bleiben).
pub fn symbole_hinzufuegen(projekt: &mut Projekt) {
    for s in ecad_lib::grundsymbole().into_iter().chain(schranksymbole()) {
        if !projekt.symbole.contains_key(&s.name) {
            // Name ist frei, daher kann das nicht fehlschlagen
            let _ = projekt.symbol_hinzufuegen(s);
        }
    }
}

/// Beispiel "Motor Direktanlauf" auf zwei Blättern. Gibt (Hauptstrom, Steuerung) zurück.
///
/// - Hauptstrom: L1–L3 → Motorschutz -Q1 → Schütz -Q2 → Klemmen -X…:1–3 → Motor -M1
/// - Steuerung: -F1 → Not-Halt → Aus-Taster → Ein-Taster (Selbsthaltung -Q2 13/14)
///   → Hilfskontakt -Q1 13/14 → Spule -Q2
///
/// Die Nummern sind die nächsten freien (im Beispielprojekt z. B. -Q1/-Q2, -M2).
///
/// Nur ein Beispiel zum Ausprobieren, keine geprüfte Schaltung!
pub fn beispiel_blatt(projekt: &mut Projekt) -> Result<(Id, Id), Fehler> {
    symbole_hinzufuegen(projekt);
    // Hauptstrom
    let h = projekt.blatt_anlegen("Motor Hauptstrom");
    projekt.schienen_satz_standard(h, SchienenSatz::Drehstrom)?;
    let y = |p: &Projekt, blatt: Id, name: &str| -> Laenge {
        p.blatt(blatt)
            .and_then(|b| b.schienen.iter().find(|s| s.potenzial == name))
            .map(|s| s.y)
            .unwrap_or_default()
    };
    let auf = |x: i64, y: Laenge| Punkt::neu(Laenge::mm(x), y);
    let mm = Punkt::mm;
    let setzen = |p: &mut Projekt, blatt: Id, sym: &str, bmk: &str, x: i64, y: i64| {
        p.bauteil_setzen(blatt, sym, bmk, Lage::bei(Punkt::mm(x, y)))
    };
    // Freie Kennzeichen holen (im Projekt kann es -Q1, -M1 … schon geben)
    let q1 = projekt.naechstes_kennzeichen("Q");
    setzen(projekt, h, "motorschutz", &q1, 100, 80)?;
    let q2 = projekt.naechstes_kennzeichen("Q");
    setzen(projekt, h, "hauptkontakte", &q2, 100, 110)?;
    let m1 = projekt.naechstes_kennzeichen("M");
    setzen(projekt, h, "motor", &m1, 100, 160)?;
    // Klemmenleiste zum Motor (Feld): -X…:1 bis 3
    let x = projekt.naechstes_kennzeichen("X");
    for (nr, (xp, l)) in [(90, "L1"), (100, "L2"), (110, "L3")]
        .into_iter()
        .enumerate()
    {
        let yl = y(projekt, h, l);
        setzen(projekt, h, "klemme", &format!("{x}:{}", nr + 1), xp, 130)?;
        projekt.leitung_ziehen(h, &[auf(xp, yl), mm(xp, 75)])?;
        projekt.leitung_ziehen(h, &[mm(xp, 85), mm(xp, 105)])?;
        projekt.leitung_ziehen(h, &[mm(xp, 115), mm(xp, 125)])?;
        projekt.leitung_ziehen(h, &[mm(xp, 135), mm(xp, 150)])?;
    }
    let pe = y(projekt, h, "PE");
    projekt.leitung_ziehen(h, &[mm(100, 170), auf(100, pe)])?;
    // Kabel von der Klemmenleiste zum Motor (Adern rechnet der Kabelplan aus)
    let w = kabel::naechstes(projekt);
    let _ = kabel::anlegen(
        projekt,
        ecad_core::Kabel {
            kennzeichen: w,
            typ: "ÖLFLEX 4G1,5".into(),
            von: x.clone(),
            nach: m1.clone(),
            laenge: "10 m".into(),
        },
    );

    // Steuerung
    let s = projekt.blatt_anlegen("Motor Steuerung");
    projekt.schienen_satz_standard(s, SchienenSatz::Steuerspannung)?;
    let (plus, minus) = (y(projekt, s, "24V+"), y(projekt, s, "24V-"));
    let f1 = projekt.naechstes_kennzeichen("F");
    let sicherung = setzen(projekt, s, "ls_1polig", &f1, 60, 50)?;
    projekt.daten_setzen(sicherung, ecad_core::WERT, "B6")?;
    for (sym, y) in [("not_halt", 70), ("taster_oeffner", 90), ("taster", 110)] {
        let k = projekt.naechstes_kennzeichen("S");
        setzen(projekt, s, sym, &k, 60, y)?;
    }
    // Teile der Geräte -Q1/-Q2 auf dem Steuerblatt: Hilfskontakte und Spule
    setzen(projekt, s, "schliesser", &q2, 80, 110)?;
    setzen(projekt, s, "schliesser", &q1, 60, 135)?;
    setzen(projekt, s, "spule", &q2, 60, 160)?;
    let leitungen: [&[(i64, i64)]; 9] = [
        &[(60, 55), (60, 65)],
        &[(60, 75), (60, 85)],
        &[(60, 95), (60, 100)],
        &[(60, 100), (60, 105)],
        &[(60, 100), (80, 100), (80, 105)],
        &[(60, 115), (60, 120)],
        &[(80, 115), (80, 120), (60, 120)],
        &[(60, 120), (60, 130)],
        &[(60, 140), (60, 155)],
    ];
    for l in leitungen {
        let punkte: Vec<Punkt> = l.iter().map(|&(x, y)| Punkt::mm(x, y)).collect();
        projekt.leitung_ziehen(s, &punkte)?;
    }
    projekt.leitung_ziehen(s, &[auf(60, plus), mm(60, 45)])?;
    projekt.leitung_ziehen(s, &[mm(60, 165), auf(60, minus)])?;
    Ok((h, s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_ist_verbunden() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        let (h, s) = beispiel_blatt(&mut p).unwrap();
        assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
        for b in [h, s] {
            let netze = ecad_core::netzliste(&p, b).unwrap();
            assert!(
                netze.offene_pins.is_empty(),
                "Blatt {b}: {:?}",
                netze.offene_pins
            );
            assert!(netze.kurzschluesse().is_empty());
        }
        // Kennzeichen sind sauber
        assert_eq!(bmk::pruefen(&p), []);
    }

    #[test]
    fn name_ist_gesetzt() {
        assert_eq!(NAME, "modul-schrank");
    }
}
