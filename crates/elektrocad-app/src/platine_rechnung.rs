//! Gemerkte Rechnung zur Platine: Luftlinien, Kurzschlüsse, Platzierung, Netze
//! und Aussparungen. Das Fenster zeichnet viele Bilder pro Sekunde, gerechnet
//! wird aber nur, wenn sich die Platine geändert hat (Vergleich am Inhalt).

use std::collections::BTreeMap;

use ecad_core::Platine;
use modul_platine::flaechen::{Aussparung, RechteckMm, flaeche_mit_aussparungen};
use modul_platine::kupfer::kupfer;
use modul_platine::luftlinien::{Luftlinie, luftlinien_mit};
use modul_platine::platzieren::{Platzfehler, platzierung_pruefen};

#[derive(Default)]
pub struct PlatinenRechnung {
    /// Platine, zu der die Ergebnisse gehören
    stand: Option<Platine>,
    pub linien: Vec<Luftlinie>,
    pub kurzschluesse: Vec<Vec<String>>,
    pub platzfehler: Vec<Platzfehler>,
    /// Netzname → Anschlüsse
    pub netze: BTreeMap<String, Vec<String>>,
    /// Zu jeder Kupferfläche: Rechteck und Aussparungen
    pub flaechen: Vec<(RechteckMm, Vec<Aussparung>)>,
}

impl PlatinenRechnung {
    /// Ergebnisse auf den Stand von `platine` bringen (rechnet nur bei Änderung).
    pub fn aktualisieren(&mut self, platine: &Platine) {
        if self.stand.as_ref() == Some(platine) {
            return;
        }
        let k = kupfer(platine);
        *self = PlatinenRechnung {
            stand: Some(platine.clone()),
            linien: luftlinien_mit(platine, &k),
            kurzschluesse: k.kurzschluesse,
            platzfehler: platzierung_pruefen(platine),
            netze: platine.netze(),
            flaechen: platine
                .flaechen
                .iter()
                .map(|f| flaeche_mit_aussparungen(platine, f))
                .collect(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::Laenge;

    #[test]
    fn rechnet_nach_jeder_aenderung_neu() {
        let mut p = crate::messen::grosse_platine(3);
        let mut r = PlatinenRechnung::default();
        r.aktualisieren(&p);
        assert_eq!(r.linien, modul_platine::luftlinien(&p));
        assert!(!r.linien.is_empty());
        let vorher = r.linien.clone();
        p.teile[0].lage.position.x.0 += Laenge::mm(3).0;
        r.aktualisieren(&p);
        assert_ne!(r.linien, vorher);
        assert_eq!(r.linien, modul_platine::luftlinien(&p));
        assert_eq!(r.platzfehler, platzierung_pruefen(&p));
        assert_eq!(r.netze, p.netze());
    }
}
