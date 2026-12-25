//! Seitenverweise an Potenzialschienen.
//!
//! Geht ein Potenzial (z. B. L1) auf einem anderen Blatt weiter, steht am
//! Schienen-Ende, wo es weitergeht:
//!
//! ```text
//!  Blatt 1:  L1 ────────────────────── 3.A1      (rechts: "wohin")
//!  Blatt 3:  1.A12 ─────────────────── L1        (links: "woher")
//! ```
//!
//! Format "Blatt.ZeileSpalte" wie in Jojos Vorlage. Die Verweise werden
//! automatisch berechnet, können aber pro Schiene von Hand überschrieben werden.

use crate::geometrie::{Laenge, Punkt};
use crate::modell::{Id, Projekt};
use crate::potenziale::Schiene;
use crate::rahmen::seitenverweis;

/// Text für "ausblenden" bei einem Verweis von Hand.
pub const AUSBLENDEN: &str = "-";

/// Verweise einer Schiene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchienenVerweis {
    pub schiene: Id,
    /// Automatischer Verweis links ("woher"), z. B. "1.A12". `None` = erstes Blatt.
    pub links_auto: Option<String>,
    /// Automatischer Verweis rechts ("wohin"), z. B. "3.A1". `None` = letztes Blatt.
    pub rechts_auto: Option<String>,
    /// Angezeigter Text links (von Hand oder automatisch, leer = nichts).
    pub links: String,
    /// Angezeigter Text rechts.
    pub rechts: String,
}

/// Was angezeigt wird: Hand-Eintrag schlägt Automatik, "-" blendet aus.
pub(crate) fn anzeigen(hand: &Option<String>, auto: &Option<String>) -> String {
    match hand.as_deref().map(str::trim) {
        Some(AUSBLENDEN) => String::new(),
        Some(t) if !t.is_empty() => t.to_string(),
        _ => auto.clone().unwrap_or_default(),
    }
}

/// Feld-Adresse eines Punkts auf einem Blatt, z. B. "3.A1".
fn adresse(projekt: &Projekt, blatt_index: usize, p: Punkt) -> Option<String> {
    let blatt = &projekt.blaetter[blatt_index];
    let feld = projekt.format_von(blatt.id).feld_bei(p)?;
    Some(seitenverweis(blatt_index + 1, feld))
}

/// Erste Schiene mit diesem Potenzial auf einem Blatt.
fn erste<'a>(projekt: &'a Projekt, blatt_index: usize, potenzial: &str) -> Option<&'a Schiene> {
    projekt.blaetter[blatt_index]
        .schienen
        .iter()
        .find(|s| s.potenzial == potenzial)
}

/// Verweise für alle Schienen eines Blatts. Leer, wenn es das Blatt nicht gibt.
pub fn schienen_verweise(projekt: &Projekt, blatt: Id) -> Vec<SchienenVerweis> {
    let Some(i) = projekt.blaetter.iter().position(|b| b.id == blatt) else {
        return Vec::new();
    };
    projekt.blaetter[i]
        .schienen
        .iter()
        .map(|s| {
            // Woher: nächstes Blatt davor mit gleichem Potenzial, dort rechtes Ende
            let links_auto = (0..i).rev().find_map(|j| {
                let andere = erste(projekt, j, &s.potenzial)?;
                // 1 nm vor dem Ende, damit das Feld sicher im Bereich liegt
                adresse(projekt, j, Punkt::neu(Laenge(andere.bis.0 - 1), andere.y))
            });
            // Wohin: nächstes Blatt danach mit gleichem Potenzial, dort linkes Ende
            let rechts_auto = (i + 1..projekt.blaetter.len()).find_map(|j| {
                let andere = erste(projekt, j, &s.potenzial)?;
                adresse(projekt, j, Punkt::neu(andere.von, andere.y))
            });
            SchienenVerweis {
                schiene: s.id,
                links: anzeigen(&s.verweis_links, &links_auto),
                rechts: anzeigen(&s.verweis_rechts, &rechts_auto),
                links_auto,
                rechts_auto,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::potenziale::SchienenSatz;

    /// Drei Blätter: 1 Drehstrom, 2 nur 24 V, 3 Drehstrom.
    fn drei_blaetter() -> (Projekt, [Id; 3]) {
        let mut p = Projekt::neu("Test");
        // Test ist für A3 quer ausgelegt
        p.blattformat = crate::Blattformat::a3_quer();
        let b1 = p.blatt_anlegen("Haupt");
        let b2 = p.blatt_anlegen("Steuerung");
        let b3 = p.blatt_anlegen("Motor");
        p.schienen_satz_standard(b1, SchienenSatz::Drehstrom)
            .unwrap();
        p.schienen_satz_standard(b2, SchienenSatz::Steuerspannung)
            .unwrap();
        p.schienen_satz_standard(b3, SchienenSatz::Drehstrom)
            .unwrap();
        (p, [b1, b2, b3])
    }

    fn finde<'a>(v: &'a [SchienenVerweis], p: &Projekt, b: Id, name: &str) -> &'a SchienenVerweis {
        let s = p
            .blatt(b)
            .unwrap()
            .schienen
            .iter()
            .find(|s| s.potenzial == name);
        let id = s.unwrap().id;
        v.iter().find(|x| x.schiene == id).unwrap()
    }

    #[test]
    fn verweise_springen_ueber_blatt_ohne_potenzial() {
        let (p, [b1, b2, b3]) = drei_blaetter();
        // Blatt 1: L1 geht auf Blatt 3 weiter (Blatt 2 hat kein L1)
        let v1 = schienen_verweise(&p, b1);
        let l1 = finde(&v1, &p, b1, "L1");
        assert_eq!(l1.links, "");
        assert_eq!(l1.rechts, "3.A1");
        // PE liegt unten (Zeile I), A3 hat 12 Spalten
        let v3 = schienen_verweise(&p, b3);
        let pe3 = finde(&v3, &p, b3, "PE");
        assert_eq!(pe3.links, "1.I12");
        assert_eq!(pe3.rechts, "");
        // Blatt 2: 24 V gibt es nur dort
        let v2 = schienen_verweise(&p, b2);
        assert!(v2.iter().all(|v| v.links.is_empty() && v.rechts.is_empty()));
    }

    #[test]
    fn von_hand_ueberschreiben_und_ausblenden() {
        let (mut p, [b1, _, _]) = drei_blaetter();
        let schienen = &mut p.blaetter[0].schienen;
        schienen[0].verweis_rechts = Some("5.B2".into()); // L1
        schienen[1].verweis_rechts = Some(AUSBLENDEN.into()); // L2
        schienen[2].verweis_rechts = Some("  ".into()); // L3: leer = automatisch
        let v = schienen_verweise(&p, b1);
        assert_eq!(v[0].rechts, "5.B2");
        assert_eq!(v[0].rechts_auto.as_deref(), Some("3.A1"));
        assert_eq!(v[1].rechts, "");
        assert_eq!(v[2].rechts, "3.A1");
    }

    #[test]
    fn blatt_einfuegen_aendert_verweise_automatisch() {
        let (mut p, [b1, _, _]) = drei_blaetter();
        // Neues Blatt 4 mit L1 und dann nach vorne an Stelle 2 schieben
        let neu = p.blatt_anlegen("Neu");
        p.schiene_setzen(neu, "L1", Laenge::mm(50)).unwrap();
        let b = p.blaetter.pop().unwrap();
        p.blaetter.insert(1, b);
        let v = schienen_verweise(&p, b1);
        // L1 bei y = 50 mm liegt in Zeile B (Zeilen 27,5 mm ab 12,5 mm)
        assert_eq!(v[0].rechts, "2.B1");
    }

    #[test]
    fn unbekanntes_blatt_gibt_nichts() {
        let (p, _) = drei_blaetter();
        assert!(schienen_verweise(&p, Id(999)).is_empty());
    }
}
