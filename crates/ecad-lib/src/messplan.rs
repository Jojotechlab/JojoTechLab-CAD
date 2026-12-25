//! Großer Plan zum Messen: viele Blätter mit vielen Strompfaden.
//!
//! ```text
//!  24V+ ─┬──────┬──────┬──
//!      -S1    -K1    -K1       je Pfad: Kontakt, Klemme, Spule oder Leuchte
//!      -X1:1  -X1:2  -X1:3
//!      -K1    -P2    -P3
//!  24V- ─┴──────┴──────┴──
//! ```

use ecad_core::{Id, Laenge, Lage, Projekt, Punkt};

/// Plan mit `blaetter` Blättern und je `pfade` Strompfaden (3 Bauteile, 4 Leitungen).
/// Immer gleich aufgebaut, damit Messungen vergleichbar sind.
pub fn grosser_plan(blaetter: usize, pfade: usize) -> Projekt {
    let mut p = Projekt::neu("Messplan");
    p.blattformat = ecad_core::Blattformat::a3_quer();
    for s in crate::grundsymbole() {
        p.symbol_hinzufuegen(s).expect("Symbolnamen sind eindeutig");
    }
    for b in 1..=blaetter {
        let blatt = p.blatt_anlegen(format!("Blatt {b}"));
        for (name, y) in [("24V+", 20), ("24V-", 180)] {
            p.schiene_setzen(blatt, name, Laenge::mm(y))
                .expect("Potenzial gibt es");
        }
        for i in 0..pfade {
            pfad(&mut p, blatt, b, i);
        }
    }
    p
}

/// Ein Strompfad. Jeder vierte hat die Spule, die nächsten drei deren Kontakte.
fn pfad(p: &mut Projekt, blatt: Id, b: usize, i: usize) {
    let x = 20 + 10 * i as i64;
    let mut setzen = |symbol: &str, bmk: String, y: i64| {
        let id = p
            .bauteil_setzen(blatt, symbol, bmk, Lage::bei(Punkt::mm(x, y)))
            .expect("Messplan ist gültig");
        // Eigene Kontaktnummern 13/14, 23/24, 33/34
        if symbol == "schliesser" {
            let z = i % 4;
            let nummern = [("13", format!("{z}3")), ("14", format!("{z}4"))];
            let nummern = nummern.map(|(a, n)| (a.to_string(), n)).into();
            p.anschluesse_setzen(id, &nummern)
                .expect("Messplan ist gültig");
        }
    };
    let schuetz = format!("-K{}", b * 1000 + i / 4);
    if i.is_multiple_of(4) {
        setzen("taster", format!("-S{}", b * 1000 + i), 50);
        setzen("spule", schuetz, 140);
    } else {
        // Erst auf 13/14 setzen, wenn es frei ist: Hilfsname, dann umbenennen
        setzen("schliesser", format!("-Q{}", b * 1000 + i), 50);
        let id = p.blatt(blatt).and_then(|b| b.bauteile.last()).map(|t| t.id);
        p.kennzeichen_aendern(id.expect("gerade gesetzt"), &schuetz)
            .expect("Messplan ist gültig");
        let leuchte = format!("-P{}", b * 1000 + i);
        p.bauteil_setzen(blatt, "meldeleuchte", leuchte, Lage::bei(Punkt::mm(x, 140)))
            .expect("Messplan ist gültig");
    }
    let klemme = format!("-X{b}:{}", i + 1);
    p.bauteil_setzen(blatt, "klemme", klemme, Lage::bei(Punkt::mm(x, 90)))
        .expect("Messplan ist gültig");
    // Leitungen, die dritte mit einem Stoß in der Mitte
    for (von, bis) in [(20, 45), (55, 85), (95, 115), (115, 135), (145, 180)] {
        p.leitung_ziehen(blatt, &[Punkt::mm(x, von), Punkt::mm(x, bis)])
            .expect("Messplan ist gültig");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messplan_ist_gueltig() {
        let p = grosser_plan(3, 8);
        assert_eq!(p.pruefen(), []);
        assert_eq!(p.blaetter[0].bauteile.len(), 24);
        assert_eq!(p.blaetter[0].leitungen.len(), 40);
        let netze = ecad_core::netzliste(&p, p.blaetter[2].id).unwrap();
        assert!(netze.offene_pins.is_empty(), "{:?}", netze.offene_pins);
        assert!(netze.netz_von("-K3000", "A1").is_some());
        assert!(netze.netz_von("-K3000", "13").is_some());
    }
}
