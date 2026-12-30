//! Zustand der kleinen Extras (Gruppe, Ebenen, Raster …) und die Blattfarben.

use std::collections::BTreeSet;
use std::rc::Rc;

use super::*;
use crate::gemerkt::Gemerkt;
use ecad_core::{Ebenen, Teilplan, Verborgen};

/// Feines Raster (Taste G).
const FEINES_RASTER: Laenge = Laenge(500_000); // 0,5 mm

pub(crate) struct Mehr {
    /// Mehrere markierte Teile (Bauteile, Leitungen, Texte)
    pub gruppe: BTreeSet<Id>,
    /// Auswahl-Rahmen wird aufgezogen: Startpunkt
    pub rahmen: Option<Punkt>,
    /// Gruppe wird gezogen: Startpunkt und Blatt vorher
    pub gruppe_zug: Option<(Punkt, ecad_core::Blatt)>,
    /// Teilschaltung an der Maus (Werkzeug "Einfügen")
    pub einfuegen: Option<Teilplan>,
    /// Texteingabe rechts soll den Cursor bekommen
    pub text_fokus: bool,
    /// Feines Raster an?
    pub fein: bool,
    pub ebenen: Ebenen,
    verborgen: Gemerkt<Verborgen>,
    /// Lineal am Rand der Zeichenfläche
    pub skala: bool,
    /// Klickbare Schilder der Schienen: (Fläche, Blattnummer)
    pub skala_ziele: Vec<(Rect, usize)>,
    pub hilfe_offen: bool,
    pub schritte: Gemerkt<Vec<String>>,
    /// Zuletzt geöffnete Projekte
    pub zuletzt: Vec<std::path::PathBuf>,
    pub sicherung: sicherung::Sicherung,
    pub suchen: suchen_fenster::SuchenFenster,
    pub vergleich: vergleich_fenster::VergleichFenster,
    pub makros: makro_fenster::MakroFenster,
    pub simulation: simulation_fenster::SimulationFenster,
    pub sps: sps_fenster::SpsFenster,
    pub etiketten: sps_fenster::EtikettenFenster,
    pub verknuepfung: verknuepfung_fenster::VerknuepfungFenster,
    pub erneuern: erneuern_fenster::ErneuernFenster,
    pub ausgabe: ausgabe::AusgabeFenster,
    pub zusatz: bauteil_zusatz::BauteilZusatz,
    pub artikel: stueck_artikel::ArtikelWahl,
    /// Meldung nach Sicherungsplan oder Prüfprotokoll
    pub protokoll_meldung: Option<String>,
    /// Alle offenen Pläne
    pub reiter: reiter::Reiter,
}

impl Default for Mehr {
    fn default() -> Self {
        Mehr {
            gruppe: BTreeSet::new(),
            rahmen: None,
            gruppe_zug: None,
            einfuegen: None,
            text_fokus: false,
            fein: false,
            ebenen: Ebenen::default(),
            verborgen: Gemerkt::default(),
            skala: true,
            skala_ziele: Vec::new(),
            hilfe_offen: std::env::var("ELEKTROCAD_HILFE").is_ok(),
            schritte: Gemerkt::default(),
            zuletzt: Vec::new(),
            sicherung: Default::default(),
            suchen: Default::default(),
            vergleich: Default::default(),
            makros: Default::default(),
            simulation: Default::default(),
            sps: Default::default(),
            etiketten: Default::default(),
            verknuepfung: Default::default(),
            erneuern: Default::default(),
            ausgabe: Default::default(),
            zusatz: Default::default(),
            artikel: Default::default(),
            protokoll_meldung: None,
            reiter: Default::default(),
        }
    }
}

/// Helligkeit einer Farbe, 0 bis 255.
fn helligkeit(c: Color32) -> i32 {
    (c.r() as i32 * 3 + c.g() as i32 * 6 + c.b() as i32) / 10
}

/// Leistungs-Symbole gehören immer zum Hauptstrom (Motor, Hauptkontakte …).
pub(crate) fn leistung(symbol: &str) -> bool {
    // Klemmen, Unterbrechungen und Trafos gibt es auch im Steuerstrom
    let beides = [
        "klemme",
        "unterbrechung",
        "trafo",
        "sicherung",
        "ls_1polig",
        "ls_2polig",
        "fi_2polig",
    ];
    let mut liste = modul_schrank::HAUPTSTROM.iter();
    !beides.contains(&symbol) && liste.any(|(n, _)| *n == symbol)
}

impl ElektroCadApp {
    /// Aktuelles Fang-Raster.
    pub(crate) fn raster(&self) -> Laenge {
        if self.mehr.fein {
            FEINES_RASTER
        } else {
            RASTER
        }
    }

    pub(crate) fn papier_farbe(&self) -> Color32 {
        let [r, g, b] = self.programm.aussehen.papier;
        Color32::from_rgb(r, g, b)
    }

    pub(crate) fn linien_farbe(&self) -> Color32 {
        let [r, g, b] = self.programm.aussehen.linien;
        Color32::from_rgb(r, g, b)
    }

    /// Farbe so lassen, wenn man sie auf dem Blatt gut sieht, sonst Linienfarbe
    /// (z. B. L2 schwarz auf dunklem Blatt).
    pub(crate) fn auf_papier(&self, c: Color32) -> Color32 {
        let papier = self.papier_farbe();
        let hell = helligkeit(papier) >= 128;
        let abstand = (helligkeit(c) - helligkeit(papier)).abs();
        // Auf hellem Papier bleibt alles, wie es im PDF aussieht
        if hell || abstand >= 60 {
            c
        } else {
            self.linien_farbe()
        }
    }

    /// Was ist ausgeblendet? Wird nur nach Änderungen neu berechnet.
    pub(crate) fn verborgen(&mut self) -> Rc<Verborgen> {
        let nummer = self.plan_nummer();
        let ebenen = self.mehr.ebenen;
        if ebenen.hauptstrom != ebenen.steuerstrom || !ebenen.hauptstrom {
            self.netz_speicher.aktualisieren(&self.projekt);
        }
        let netze = self.netz_speicher.listen();
        let projekt = &self.projekt;
        self.mehr.verborgen.holen(nummer, || {
            ecad_core::ebenen::verborgen(projekt, netze, &ebenen, &leistung)
        })
    }

    /// Was liegt bei `p`? Ausgeblendetes lässt sich nicht anklicken.
    pub(crate) fn treffer_bei(&mut self, p: Punkt) -> Option<Treffer> {
        let t = treffer(&self.projekt, self.blatt, p, Laenge::mm(1))?;
        let v = self.verborgen();
        let weg = match t {
            Treffer::Bauteil(id) | Treffer::Leitung(id) | Treffer::Raum(id) => v.ist(id),
            Treffer::Text(_) => v.beschriftung,
        };
        (!weg).then_some(t)
    }

    /// Menü "Ansicht": Ebenen, Raster, Lineal.
    pub(crate) fn ansicht_menue(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Ansicht ⏷", |ui| {
            if ui.button("Alles zeigen").clicked() {
                self.eingepasst = false;
                ui.close();
            }
            ui.toggle_value(&mut self.mehr.skala, "Lineal am Rand");
            ui.toggle_value(&mut self.mehr.fein, "Feines Raster 0,5 mm (G)");
            ui.separator();
            ui.strong("Ebenen");
            let vorher = self.mehr.ebenen;
            let e = &mut self.mehr.ebenen;
            ui.checkbox(&mut e.hauptstrom, "Hauptstrom")
                .on_hover_text("Alles an L1–L3, N, PE und Leistungs-Symbole");
            ui.checkbox(&mut e.steuerstrom, "Steuerstrom");
            ui.checkbox(&mut e.beschriftung, "Beschriftung")
                .on_hover_text("Texte und Leitungsdaten");
            ui.checkbox(&mut e.querverweise, "Querverweise");
            ui.weak("Gilt auch für PDF, PNG und DXF.");
            if vorher != self.mehr.ebenen {
                self.mehr.verborgen = Gemerkt::default();
                // Unsichtbares darf nicht markiert bleiben (Entf!)
                self.auswahl = None;
                self.mehr.gruppe.clear();
            }
        });
    }

    /// Hinweis auf der Zeichenfläche, solange etwas ausgeblendet ist.
    pub(crate) fn ebenen_hinweis(&self, maler: &egui::Painter, flaeche: Rect) {
        if self.mehr.ebenen.alle_an() {
            return;
        }
        let text = format!("Ausgeblendet: {}", self.mehr.ebenen.ausgeblendet());
        let schrift = FontId::proportional(14.0);
        let ort = flaeche.center_bottom() - Vec2::new(0.0, 12.0);
        let orange = Color32::from_rgb(200, 95, 0);
        let bild = maler.layout_no_wrap(text, schrift, Color32::WHITE);
        let r = Align2::CENTER_BOTTOM.anchor_size(ort, bild.size());
        maler.rect_filled(r.expand(6.0), 4.0, orange);
        maler.galley(r.min, bild, Color32::WHITE);
    }

    /// Einfache Tasten: G = Raster, F1 = Hilfe, Strg+F = Suchen.
    pub(crate) fn extra_tasten(&mut self, ctx: &egui::Context) {
        let (g, f1, suchen) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::G) && i.modifiers.is_none(),
                i.key_pressed(egui::Key::F1),
                i.modifiers.command && i.key_pressed(egui::Key::F),
            )
        });
        if f1 {
            self.mehr.hilfe_offen = !self.mehr.hilfe_offen;
        }
        if suchen {
            self.mehr.suchen.offen = true;
        }
        let platine = self.platinen.flaeche.maus_drauf;
        if g && !ctx.wants_keyboard_input() && !self.sym.aktiv && !platine && !self.fb.an {
            self.mehr.fein = !self.mehr.fein;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ebenen_blenden_aus_und_schuetzen() {
        let mut app = ElektroCadApp::neu();
        // Blatt 6: Motor (Hauptstrom), Blatt 7: Steuerung
        let motor = app.projekt.blaetter[5].id;
        app.blatt_wechseln(motor);
        assert!(app.verborgen().ids.is_empty());
        let m = app.projekt.blatt(motor).unwrap().bauteile.clone();
        let m = m.iter().find(|t| leistung(&t.symbol)).unwrap();
        assert!(app.treffer_bei(m.lage.position).is_some());
        app.mehr.ebenen.hauptstrom = false;
        app.mehr.verborgen = Gemerkt::default();
        assert!(app.verborgen().ist(m.id));
        assert_eq!(app.treffer_bei(m.lage.position), None);
        app.mehr.ebenen = Ebenen {
            steuerstrom: false,
            ..Ebenen::default()
        };
        app.mehr.verborgen = Gemerkt::default();
        assert!(!app.verborgen().ist(m.id));
        assert!(!app.verborgen().ids.is_empty(), "Steuerung ist weg");
    }

    #[test]
    fn schwarz_bleibt_auf_dunklem_blatt_sichtbar() {
        let mut app = ElektroCadApp::neu();
        assert_eq!(app.auf_papier(Color32::BLACK), Color32::BLACK);
        app.programm.aussehen.papier = [30, 30, 30];
        app.programm.aussehen.linien = [230, 230, 230];
        assert_eq!(app.auf_papier(Color32::BLACK), app.linien_farbe());
    }
}
