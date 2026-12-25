//! Verbindungspunkte: Wo Leitungen abzweigen, kommt ein dicker Punkt hin.
//! Leitungen, die sich nur kreuzen, bekommen keinen (sie sind nicht verbunden).

use crate::geometrie::auf_strecke;
use crate::schnell::SchnellSet;
use crate::strecken::StreckenIndex;
use crate::{Id, Projekt, Punkt};

/// Punkte mit mindestens drei Abgängen: Leitung in verschiedene Richtungen,
/// ein Pin zählt als ein Abgang. Punkte auf Potenzialschienen fehlen hier,
/// die werden in der Farbe der Schiene gezeichnet.
pub fn verbindungspunkte(projekt: &Projekt, blatt: Id) -> Vec<Punkt> {
    let Some(b) = projekt.blatt(blatt) else {
        return Vec::new();
    };
    let mut enden: Vec<(i64, i64)> = b
        .leitungen
        .iter()
        .flat_map(|l| l.enden())
        .map(|p| (p.x.0, p.y.0))
        .collect();
    enden.sort_unstable();
    enden.dedup();
    let pins: SchnellSet<(i64, i64)> = b
        .bauteile
        .iter()
        .flat_map(|t| {
            let symbol = projekt.symbole.get(&t.symbol);
            symbol
                .into_iter()
                .flat_map(|s| &s.pins)
                .map(|p| t.lage.anwenden(p.position))
        })
        .map(|p| (p.x.0, p.y.0))
        .collect();
    let strecken: Vec<(Punkt, Punkt)> = b.leitungen.iter().flat_map(|l| l.strecken()).collect();
    let index = StreckenIndex::neu(strecken.iter().copied().zip(0..));
    enden
        .into_iter()
        .filter(|e| {
            let p = Punkt::neu(crate::Laenge(e.0), crate::Laenge(e.1));
            if b.schienen.iter().any(|s| {
                let (a, z) = s.strecke();
                auf_strecke(p, a, z)
            }) {
                return false;
            }
            // Gleiche Richtung (Leitungen übereinander) zählt nur einmal
            let mut richtungen = Vec::new();
            for (a, z) in index.bei(p).map(|i| strecken[i]) {
                for q in [a, z] {
                    if q != p && !richtungen.contains(&richtung(p, q)) {
                        richtungen.push(richtung(p, q));
                    }
                }
            }
            richtungen.len() + usize::from(pins.contains(e)) >= 3
        })
        .map(|(x, y)| Punkt::neu(crate::Laenge(x), crate::Laenge(y)))
        .collect()
}

/// Richtung als gekürzter Bruch, damit gleiche Richtungen gleich sind.
fn richtung(von: Punkt, nach: Punkt) -> (i64, i64) {
    let (x, y) = (nach.x.0 - von.x.0, nach.y.0 - von.y.0);
    let (mut a, mut b) = (x.abs(), y.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (x / a.max(1), y / a.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abzweig_ja_kreuzung_nein() {
        let mut p = Projekt::neu("Test");
        let b = p.blatt_anlegen("1");
        let mm = Punkt::mm;
        p.leitung_ziehen(b, &[mm(0, 20), mm(100, 20)]).unwrap();
        // Kreuzung
        p.leitung_ziehen(b, &[mm(30, 0), mm(30, 50)]).unwrap();
        assert!(verbindungspunkte(&p, b).is_empty());
        // Abzweig nach unten
        p.leitung_ziehen(b, &[mm(60, 20), mm(60, 50)]).unwrap();
        assert_eq!(verbindungspunkte(&p, b), [mm(60, 20)]);
        // Verlängerung geradeaus und Knick: kein Punkt
        p.leitung_ziehen(b, &[mm(100, 20), mm(120, 20), mm(120, 40)])
            .unwrap();
        assert_eq!(verbindungspunkte(&p, b), [mm(60, 20)]);
        // Abzweig genau auf einer Ecke
        p.leitung_ziehen(b, &[mm(120, 20), mm(140, 20)]).unwrap();
        assert_eq!(verbindungspunkte(&p, b), [mm(60, 20), mm(120, 20)]);
    }

    #[test]
    fn auf_schienen_kein_zweiter_punkt() {
        let mut p = Projekt::neu("Test");
        let b = p.blatt_anlegen("1");
        p.schiene_setzen(b, "L1", crate::Laenge::mm(50)).unwrap();
        for y in [30, 70] {
            p.leitung_ziehen(b, &[Punkt::mm(60, 50), Punkt::mm(60, y)])
                .unwrap();
        }
        p.leitung_ziehen(b, &[Punkt::mm(60, 50), Punkt::mm(80, 60)])
            .unwrap();
        assert!(verbindungspunkte(&p, b).is_empty());
    }
}
