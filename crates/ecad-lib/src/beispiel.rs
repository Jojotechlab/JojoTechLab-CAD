//! Beispiel-Plan zum Ausprobieren:
//! Blatt 1 Licht (L1/N), Blatt 2 Steuerung (24 V, Schütz -K1), Blatt 3 Motor über -K1 und -X1.

use ecad_core::{Id, Laenge, Lage, Projekt, Punkt, SchienenSatz};

/// Einfacher Lichtstromkreis. Gibt Projekt und Blatt zurück.
pub fn schalter_lampe() -> (Projekt, Id) {
    let mut p = Projekt::neu("Beispiel: Lichtschaltung");
    // Beispiel ist für A3 quer gezeichnet (neue Projekte sind sonst A4)
    p.blattformat = ecad_core::Blattformat::a3_quer();
    p.schriftfeld.titel = "Lichtschaltung".into();
    p.schriftfeld.dokumentenart = "Stromlaufplan".into();
    p.schriftfeld.massstab = "1:1".into();
    p.schriftfeld.sachnummer = "Blatt {blatt} von {blaetter}".into();
    p.schriftfeld.firma = "{kunde}".into();
    p.schriftfeld.ausgabedatum = "{datum}".into();
    p.variablen.insert("kunde".into(), "Muster GmbH".into());
    // Eigene Grundsymbole aus der Bibliothek
    for s in crate::grundsymbole() {
        p.symbol_hinzufuegen(s).expect("Symbolnamen sind eindeutig");
    }

    // Blatt 1: Licht zwischen L1 (oben) und N (unten)
    let b = p.blatt_anlegen("Licht");
    p.schienen_satz_standard(b, SchienenSatz::Wechselstrom)
        .expect("Blatt gibt es");
    let y = |p: &Projekt, blatt: Id, name: &str| -> i64 {
        let s = p.blatt(blatt).expect("Blatt gibt es").schienen.iter();
        let y = s
            .filter(|s| s.potenzial == name)
            .map(|s| s.y)
            .next()
            .expect("Schiene gibt es");
        y.0
    };
    let setzen = |p: &mut Projekt, blatt: Id, sym: &str, bmk: &str, x: i64, y: i64| {
        p.bauteil_setzen(blatt, sym, bmk, Lage::bei(Punkt::mm(x, y)))
            .expect("Beispiel ist gültig");
    };
    let ziehen = |p: &mut Projekt, blatt: Id, punkte: &[Punkt]| {
        p.leitung_ziehen(blatt, punkte)
            .expect("Beispiel ist gültig");
    };
    let nm = |x: i64, y_nm: i64| Punkt::neu(Laenge::mm(x), Laenge(y_nm));
    setzen(&mut p, b, "schliesser", "-S1", 60, 80);
    setzen(&mut p, b, "lampe", "-E1", 60, 110);
    let (l1, n) = (y(&p, b, "L1"), y(&p, b, "N"));
    ziehen(&mut p, b, &[nm(60, l1), Punkt::mm(60, 75)]);
    ziehen(&mut p, b, &[Punkt::mm(60, 85), Punkt::mm(60, 105)]);
    ziehen(&mut p, b, &[Punkt::mm(60, 115), nm(60, n)]);

    // Blatt 2: Taster -S2 schaltet Spule -K1, Kontakt -K1 13/14 die Meldeleuchte (A4 quer)
    let steuerung = p.blatt_anlegen("Steuerung");
    let a4 = ecad_core::Vorlage::mitgeliefert()[1]
        .format()
        .expect("Vorlage ist gültig");
    p.vorlage_setzen(steuerung, a4, false)
        .expect("Blatt gibt es");
    p.schienen_satz_standard(steuerung, SchienenSatz::Steuerspannung)
        .expect("Blatt gibt es");
    let (plus, minus) = (y(&p, steuerung, "24V+"), y(&p, steuerung, "24V-"));
    // Pfad 1: -S2 und Spule -K1
    setzen(&mut p, steuerung, "taster", "-S2", 60, 50);
    setzen(&mut p, steuerung, "spule", "-K1", 60, 100);
    ziehen(&mut p, steuerung, &[nm(60, plus), Punkt::mm(60, 45)]);
    ziehen(&mut p, steuerung, &[Punkt::mm(60, 55), Punkt::mm(60, 95)]);
    ziehen(&mut p, steuerung, &[Punkt::mm(60, 105), nm(60, minus)]);
    // Pfad 2: Hilfskontakt -K1 13/14 und Meldeleuchte -P1
    setzen(&mut p, steuerung, "schliesser", "-K1", 160, 50);
    setzen(&mut p, steuerung, "meldeleuchte", "-P1", 160, 100);
    ziehen(&mut p, steuerung, &[nm(160, plus), Punkt::mm(160, 45)]);
    ziehen(&mut p, steuerung, &[Punkt::mm(160, 55), Punkt::mm(160, 95)]);
    ziehen(&mut p, steuerung, &[Punkt::mm(160, 105), nm(160, minus)]);

    // Blatt 3: Motor an Drehstrom
    let motor = p.blatt_anlegen("Hauptstrom");
    p.schienen_satz_standard(motor, SchienenSatz::Drehstrom)
        .expect("Blatt gibt es");
    // Hauptkontakte -K1, Klemmen -X1:1..3, Motor -M1
    setzen(&mut p, motor, "hauptkontakte", "-K1", 120, 80);
    setzen(&mut p, motor, "motor", "-M1", 120, 150);
    for (nr, (x, name)) in [(110, "L1"), (120, "L2"), (130, "L3")]
        .into_iter()
        .enumerate()
    {
        let oben = y(&p, motor, name);
        setzen(&mut p, motor, "klemme", &format!("-X1:{}", nr + 1), x, 115);
        ziehen(&mut p, motor, &[nm(x, oben), Punkt::mm(x, 75)]);
        ziehen(&mut p, motor, &[Punkt::mm(x, 85), Punkt::mm(x, 110)]);
        ziehen(&mut p, motor, &[Punkt::mm(x, 120), Punkt::mm(x, 140)]);
    }
    let pe = y(&p, motor, "PE");
    ziehen(&mut p, motor, &[Punkt::mm(120, 160), nm(120, pe)]);
    (p, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_ist_vollstaendig_verbunden() {
        let (p, b) = schalter_lampe();
        assert!(p.pruefen().is_empty());
        let netze = ecad_core::netzliste(&p, b).unwrap();
        assert_eq!(netze.netze.len(), 3);
        assert!(netze.offene_pins.is_empty());
        assert_eq!(netze.netz_von("-S1", "13").unwrap().name, "L1");
        // Kein Blatt hat einen Kurzschluss oder offene Pins
        for blatt in &p.blaetter {
            let liste = ecad_core::netzliste(&p, blatt.id).unwrap();
            assert!(liste.kurzschluesse().is_empty(), "{}", liste.als_text());
            assert!(liste.offene_pins.is_empty(), "{}", liste.als_text());
        }
        // L1 geht über Blatt 1 und Blatt 3
        let l1 = &ecad_core::potenzial_anschluesse(&p)["L1"];
        assert_eq!(l1.iter().map(|(nr, _)| *nr).collect::<Vec<_>>(), [1, 3]);
        // Seitenverweis: L1 auf Blatt 1 zeigt auf Blatt 3
        let v = ecad_core::schienen_verweise(&p, b);
        assert_eq!(v[0].rechts, "3.A1");
        // Schütz -K1: Spule auf Blatt 2, Kontakte auf Blatt 2 und 3
        let spule = p.blaetter[1].bauteile[1].id;
        let spiegel = ecad_core::kontaktspiegel(&p, spule);
        let pins: Vec<&str> = spiegel.iter().map(|k| k.pins.as_str()).collect();
        assert_eq!(pins, ["1/2", "3/4", "5/6", "13/14"]);
        // Klemmenleiste -X1 mit 3 Klemmen, Klemme 1 an L1 über -K1
        let x1 = &ecad_core::klemmenleisten(&p)["-X1"];
        assert_eq!(x1.len(), 3);
    }
}
