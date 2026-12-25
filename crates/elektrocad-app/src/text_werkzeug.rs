//! Werkzeug "Text": freie Texte setzen, ändern und zeichnen.

use super::*;
use ecad_core::texte::TEXT_HOEHE;

impl ElektroCadApp {
    /// Klick mit dem Text-Werkzeug: Text anlegen und gleich beschriften.
    pub(crate) fn text_klick(&mut self, p: Punkt) {
        let vorher = self.projekt.clone();
        if let Ok(id) = self.projekt.text_setzen(self.blatt, p, "Text", TEXT_HOEHE) {
            self.verlauf.merken(&vorher);
            self.geaendert = true;
            self.werkzeug = "Auswahl";
            self.auswahl = Some(Treffer::Text(id));
            self.auswahl_geaendert();
            self.eigenschaften_offen = true;
            self.mehr.text_fokus = true;
        }
    }

    /// Eigenschaften des markierten Textes.
    pub(crate) fn text_bearbeiten(&mut self, ui: &mut egui::Ui, id: Id) {
        ui.heading("Text");
        let fokus_holen = std::mem::take(&mut self.mehr.text_fokus);
        let vorher = self.projekt.text(id).cloned();
        let (mut merken, mut geaendert) = (false, false);
        if let Ok(t) = self.projekt.text_mut(id) {
            let feld = ui.add(
                egui::TextEdit::multiline(&mut t.text)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            if fokus_holen {
                feld.request_focus();
                select_all(ui.ctx(), feld.id, t.text.chars().count());
            }
            merken |= feld.gained_focus() && !fokus_holen;
            geaendert |= feld.changed();
            ui.horizontal(|ui| {
                ui.label("Höhe");
                let mut h = t.hoehe.als_mm();
                let f = ui.add(
                    egui::DragValue::new(&mut h)
                        .range(1.0..=50.0)
                        .speed(0.1)
                        .suffix(" mm"),
                );
                merken |= f.drag_started() || f.gained_focus();
                if f.changed() {
                    t.hoehe = Laenge::mm_f(h);
                    geaendert = true;
                }
            });
        }
        if merken && let Some(alt) = vorher {
            // Stand vor der Eingabe merken
            let mut p = self.projekt.clone();
            if let Ok(t) = p.text_mut(id) {
                *t = alt;
            }
            self.verlauf.merken(&p);
        }
        self.geaendert |= geaendert;
        ui.weak("Mehrere Zeilen gehen. {blattname}, {datum} … werden ersetzt.");
        if ui.button("Löschen (Entf)").clicked() {
            self.auswahl_loeschen();
        }
    }

    /// Freie Texte des Blatts zeichnen. Leere Texte als kleines Kästchen.
    pub(crate) fn texte_zeichnen(&self, maler: &egui::Painter, mitte: Pos2, farbe: Color32) {
        let Some(b) = self.projekt.blatt(self.blatt) else {
            return;
        };
        if b.texte.is_empty() {
            return;
        }
        let kontext = self.kontext();
        for t in &b.texte {
            let roh = if t.text.trim().is_empty() {
                "▢"
            } else {
                &t.text
            };
            let inhalt = ecad_core::variablen::ersetzen(roh, &kontext, &self.projekt.variablen);
            for (p, zeile) in t.zeilen(&inhalt) {
                let h = t.hoehe.als_mm();
                self.text(maler, mitte, p, Align2::LEFT_CENTER, zeile, h, farbe);
            }
        }
    }
}

/// Ganzen Inhalt eines Textfelds markieren: Tippen ersetzt ihn.
fn select_all(ctx: &egui::Context, id: egui::Id, zeichen: usize) {
    let mut zustand = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let bereich = egui::text::CCursorRange::two(
        egui::text::CCursor::new(0),
        egui::text::CCursor::new(zeichen),
    );
    zustand.cursor.set_char_range(Some(bereich));
    zustand.store(ctx, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_setzen_und_loeschen() {
        let mut app = ElektroCadApp::neu();
        app.werkzeug = "Text";
        app.text_klick(Punkt::mm(20, 30));
        assert_eq!(app.werkzeug, "Auswahl");
        let texte = |a: &ElektroCadApp| a.projekt.blatt(a.blatt).unwrap().texte.len();
        assert_eq!(texte(&app), 1);
        // Der Text lässt sich anklicken und verschieben
        assert!(matches!(
            app.treffer_bei(Punkt::mm(22, 30)),
            Some(Treffer::Text(_))
        ));
        app.auswahl_schieben(2, 0);
        assert_eq!(
            app.projekt.blatt(app.blatt).unwrap().texte[0].position,
            Punkt::mm(25, 30)
        );
        app.auswahl_loeschen();
        assert_eq!(texte(&app), 0);
    }
}
