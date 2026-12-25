//! Modul Platine: Footprints, PCB-Layout, DRC/ERC, Gerber-Export.
//!
//! - P1: eingebaute Footprints und Beispiel-Bauteile mit Pin-Pad-Zuordnung
//! - P2: Übernahme Schaltplan → Platine, Netze über Blätter, Luftlinien
//! - P3: Platzieren (verschieben, drehen, Unterseite, Prüfung)
//! - P4: Leiterbahnen und Vias (Kupfer-Verbindungen, Kurzschluss, Routen)
//! - P5: DRC/ERC (`drc`), Strom-Richtwert pro Bahnbreite (`strom`)
//! - P6: Fertigungsdaten: Gerber, Bohrdatei, Stückliste (`fertigung`, `gerber`)
//! - P7: Export als KiCad-Platine (`kicad_pcb`), z. B. für SolidCraft
//! - P8: 3D-Modell als STEP (`platine_3d`, `step`)
//!
//! Das Datenmodell liegt im Kern (`ecad_core::footprint`, `ecad_core::platine`).

pub mod bauteile;
pub mod drc;
pub mod fertigung;
pub mod flaechen;
pub mod footprints;
mod geometrie;
pub mod gerber;
pub mod isolation;
pub mod kicad_pcb;
pub mod kupfer;
pub mod luftlinien;
pub mod netze;
mod netze_gruppen;
pub mod platine_3d;
pub mod platzieren;
pub mod routen;
pub mod standard;
pub mod step;
pub mod strom;
pub mod uebernahme;

#[cfg(test)]
mod drc_tests;
#[cfg(test)]
mod fertigung_tests;
#[cfg(test)]
mod kicad_pcb_tests;
#[cfg(test)]
mod kupfer_tests;
#[cfg(test)]
mod uebernahme_tests;

pub use footprints::grundfootprints;
pub use luftlinien::{Luftlinie, luftlinien};
pub use uebernahme::{Bericht, uebernehmen};

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::pinbelegung;
    use ecad_lib::Datenbank;

    #[test]
    fn name_ist_gesetzt() {
        assert_eq!(NAME, "modul-platine");
    }

    #[test]
    fn beispiel_bauteile_passen_zum_footprint() {
        let db = Datenbank::im_speicher().unwrap();
        let symbole = modul_haus::bastel::bastelsymbole();
        bauteile::beispiel_fuellen(&db, &symbole).unwrap();
        let mit_fp: Vec<_> = db
            .alle()
            .unwrap()
            .into_iter()
            .filter(|e| !e.footprint.is_empty())
            .collect();
        assert_eq!(mit_fp.len(), 8);
        for e in &mit_fp {
            let s = db.symbol(&e.symbol).unwrap().expect("Symbol fehlt");
            let fp = db.footprint(&e.footprint).unwrap().unwrap();
            let p = pinbelegung::pruefen(&s, &fp, &e.pinbelegung);
            assert!(p.ist_ok(), "{}: {:?}", e.bezeichnung, p.meldungen());
        }
        // LED: Kathode auf Pad 1
        let led = db.suchen("LED rot").unwrap().remove(0);
        assert_eq!(led.pinbelegung["K"], "1");
        // Zweites Füllen legt nichts doppelt an
        bauteile::beispiel_fuellen(&db, &symbole).unwrap();
        assert_eq!(db.alle().unwrap().len(), 8);
    }

    #[test]
    fn vorschlag_passt_fuer_led_und_dip() {
        let symbole = modul_haus::bastel::bastelsymbole();
        let led = symbole.iter().find(|s| s.name == "led").unwrap();
        let fp = footprints::led_rund("LED-5mm", 5.0);
        let b = pinbelegung::vorschlag(led, &fp);
        assert_eq!(b["K"], "1");
        assert!(pinbelegung::pruefen(led, &fp, &b).ist_ok());
    }
}
