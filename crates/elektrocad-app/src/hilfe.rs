//! Tastenübersicht (F1) und Liste der letzten Schritte (Rückgängig).

use super::*;

/// So viele Schritte zeigt die Liste.
const SCHRITTE: usize = 15;

/// (Überschrift, [(Taste, Wirkung)])
const TASTEN: [(&str, &[(&str, &str)]); 4] = [
    (
        "Zeichnen",
        &[
            ("Klick", "markieren / setzen"),
            ("Ziehen auf leerer Fläche", "mehrere Teile markieren"),
            ("Umschalt + Klick", "Teil dazu oder weg"),
            ("R", "drehen"),
            ("H / V", "spiegeln: links/rechts, oben/unten"),
            ("Entf", "löschen"),
            ("Pfeile", "einen Rasterschritt schieben"),
            ("Enter / Doppelklick", "Leitung fertig"),
            ("Esc", "abbrechen, zurück zur Auswahl"),
        ],
    ),
    (
        "Bearbeiten",
        &[
            ("Strg+Z / Strg+Y", "rückgängig / wiederholen"),
            ("Strg+C / X / V", "kopieren / ausschneiden / einfügen"),
            ("Strg+A", "alles auf dem Blatt markieren"),
            ("Strg+F", "suchen und ersetzen"),
        ],
    ),
    (
        "Ansicht",
        &[
            ("Mausrad", "Zoom"),
            ("Rechte oder mittlere Taste ziehen", "Blatt verschieben"),
            ("Bild auf / Bild ab", "Blatt wechseln"),
            ("G", "Raster 2,5 mm / 0,5 mm"),
            ("F1", "diese Übersicht"),
        ],
    ),
    (
        "Datei",
        &[
            ("Strg+N", "neues Projekt"),
            ("Strg+O", "öffnen"),
            ("Strg+S", "speichern"),
            ("Strg+Umschalt+S", "speichern unter"),
        ],
    ),
];

impl ElektroCadApp {
    pub(crate) fn hilfe_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.mehr.hilfe_offen;
        egui::Window::new("Tasten (F1)")
            .open(&mut offen)
            .resizable(false)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| {
                egui::Grid::new("tasten")
                    .num_columns(2)
                    .spacing([24.0, 5.0])
                    .show(ui, |ui| {
                        for (titel, tasten) in TASTEN {
                            ui.heading(titel);
                            ui.end_row();
                            for (taste, wirkung) in tasten {
                                ui.strong(*taste);
                                ui.label(*wirkung);
                                ui.end_row();
                            }
                        }
                    });
            });
        self.mehr.hilfe_offen = offen;
    }

    /// Kleiner Knopf neben "Rückgängig": letzte Schritte mit Text, Klick geht zurück.
    pub(crate) fn schritte_menue(&mut self, ui: &mut egui::Ui) {
        if !self.verlauf.kann_zurueck() {
            return;
        }
        let mut zurueck = 0;
        ui.menu_button("⏷", |ui| {
            ui.set_min_width(260.0);
            ui.weak("Klick = zurück bis vor diesen Schritt");
            let nummer = self.plan_nummer();
            let (verlauf, projekt) = (&self.verlauf, &self.projekt);
            let texte = self
                .mehr
                .schritte
                .holen(nummer, || verlauf.schritte(projekt, SCHRITTE));
            for (i, t) in texte.iter().enumerate() {
                if ui.button(format!("{}. {t}", i + 1)).clicked() {
                    zurueck = i + 1;
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Letzte Schritte");
        for _ in 0..zurueck {
            self.rueckgaengig(false);
        }
    }
}
