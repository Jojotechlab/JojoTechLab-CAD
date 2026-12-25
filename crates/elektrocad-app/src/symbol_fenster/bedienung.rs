//! Tastenkürzel und Bearbeiten-Leiste (ausgelagert aus symbol_fenster.rs, unverändert).

use super::*;

impl SymbolEditor {
    /// Tasten, solange die Maus über dem Symbol-Editor ist.
    pub(crate) fn tasten(&mut self, ctx: &egui::Context) {
        if !self.aktiv || ctx.wants_keyboard_input() {
            return;
        }
        let (strg, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let taste = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
        // Kopieren/Ausschneiden/Einfügen kommen bei egui als eigene Ereignisse
        let (kopieren, ausschneiden, einfuegen) = ctx.input(|i| {
            let mut k = (false, false, false);
            for e in &i.events {
                match e {
                    egui::Event::Copy => k.0 = true,
                    egui::Event::Cut => k.1 = true,
                    egui::Event::Paste(_) => k.2 = true,
                    _ => {}
                }
            }
            k
        });
        if taste(egui::Key::Enter) && self.werkzeug == SWerkzeug::Linie {
            self.linie_fertig();
        }
        if taste(egui::Key::Escape) {
            self.punkte.clear();
            self.auswahl.clear();
        }
        if taste(egui::Key::Delete) || taste(egui::Key::Backspace) {
            self.auswahl_loeschen();
        }
        if strg && taste(egui::Key::Z) {
            self.zurueck(shift);
        }
        if strg && taste(egui::Key::Y) {
            self.zurueck(true);
        }
        if strg && taste(egui::Key::A) {
            self.auswahl = se::alle(&self.symbol);
            self.werkzeug = SWerkzeug::Auswahl;
        }
        if kopieren {
            self.kopieren(ctx);
        }
        if ausschneiden && self.kopieren(ctx) {
            self.auswahl_loeschen();
        }
        if einfuegen {
            self.einfuegen();
        }
        // Strg+D = duplizieren
        if strg && taste(egui::Key::D) && self.kopieren(ctx) {
            self.einfuegen();
        }
        if !strg {
            // Werkzeug wählen: A, L, E, K, B, T, P
            for w in SWerkzeug::ALLE {
                if taste(w.taste()) {
                    self.werkzeug = w;
                    self.punkte.clear();
                }
            }
            if taste(egui::Key::G) {
                self.gitter = !self.gitter;
            }
            if taste(egui::Key::Plus) || taste(egui::Key::Equals) {
                self.zoomen(1.25, Vec2::ZERO);
            }
            if taste(egui::Key::Minus) {
                self.zoomen(1.0 / 1.25, Vec2::ZERO);
            }
            if taste(egui::Key::Num0) {
                self.einpassen = true;
            }
            if taste(egui::Key::F1) {
                self.hilfe_offen = !self.hilfe_offen;
            }
            if taste(egui::Key::R) {
                self.drehen();
            }
            if taste(egui::Key::H) {
                self.spiegeln(true);
            }
            if taste(egui::Key::F) && !self.auswahl.is_empty() {
                self.fuellung();
            }
            if taste(egui::Key::V) {
                self.spiegeln(false);
            }
            if taste(egui::Key::ArrowLeft) {
                self.schieben(-1, 0);
            }
            if taste(egui::Key::ArrowRight) {
                self.schieben(1, 0);
            }
            if taste(egui::Key::ArrowUp) {
                self.schieben(0, -1);
            }
            if taste(egui::Key::ArrowDown) {
                self.schieben(0, 1);
            }
        }
    }

    pub(crate) fn auswahl_loeschen(&mut self) {
        if !self.auswahl.is_empty() {
            let a = std::mem::take(&mut self.auswahl);
            self.aendern(|s| se::elemente_loeschen(s, &a));
        }
    }

    /// Werkzeugleiste: Bearbeiten und Ansicht.
    pub(crate) fn leiste_bearbeiten(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            let gewaehlt = !self.auswahl.is_empty();
            if ui
                .add_enabled(gewaehlt, egui::Button::new("Kopieren"))
                .on_hover_text("Strg+C")
                .clicked()
            {
                self.kopieren(ctx);
            }
            if ui
                .add_enabled(!self.ablage.ist_leer(), egui::Button::new("Einfügen"))
                .on_hover_text("Strg+V")
                .clicked()
            {
                self.einfuegen();
            }
            if ui
                .add_enabled(gewaehlt, egui::Button::new("Duplizieren"))
                .on_hover_text("Strg+D")
                .clicked()
                && self.kopieren(ctx)
            {
                self.einfuegen();
            }
            ui.separator();
            let was = if gewaehlt { "Auswahl" } else { "ganzes Symbol" };
            if ui
                .button("⟲ Drehen")
                .on_hover_text(format!("R: {was} um 90° drehen"))
                .clicked()
            {
                self.drehen();
            }
            if ui
                .button("↔ Spiegeln")
                .on_hover_text(format!("H: {was} links/rechts spiegeln"))
                .clicked()
            {
                self.spiegeln(true);
            }
            if ui
                .button("↕ Spiegeln")
                .on_hover_text(format!("V: {was} oben/unten spiegeln"))
                .clicked()
            {
                self.spiegeln(false);
            }
            if ui
                .add_enabled(gewaehlt, egui::Button::new("◼ Füllung"))
                .on_hover_text("F: Füllung der Auswahl an/aus")
                .clicked()
            {
                self.fuellung();
            }
            ui.separator();
            if ui
                .button("−")
                .on_hover_text("Verkleinern (Mausrad)")
                .clicked()
            {
                self.zoomen(1.0 / 1.25, Vec2::ZERO);
            }
            if ui
                .button("+")
                .on_hover_text("Vergrößern (Mausrad)")
                .clicked()
            {
                self.zoomen(1.25, Vec2::ZERO);
            }
            if ui.button("Einpassen").clicked() {
                self.einpassen = true;
            }
            if ui.button("100 %").clicked() {
                self.zoom = ZOOM_START;
                self.versatz = Vec2::ZERO;
            }
            ui.checkbox(&mut self.gitter, "Gitter").on_hover_text("G");
            egui::ComboBox::from_id_salt("sym_fang")
                .selected_text(format!("Fang {} mm", self.fang_mm).replace('.', ","))
                .show_ui(ui, |ui| {
                    for f in FANG_STUFEN {
                        ui.selectable_value(
                            &mut self.fang_mm,
                            f,
                            format!("{f} mm").replace('.', ","),
                        );
                    }
                })
                .response
                .on_hover_text("Raster für Grafik. Pins haben ein eigenes Raster (rechts).");
            let mm = |r: Laenge| format!("{} mm", r.als_mm()).replace('.', ",");
            egui::ComboBox::from_id_salt("sym_pin_raster")
                .selected_text(format!("Pins {}", mm(self.pin_raster)))
                .show_ui(ui, |ui| {
                    for r in se::PIN_RASTER_STUFEN {
                        let text = if r == se::SYMBOL_RASTER {
                            format!("{} (Standard)", mm(r))
                        } else {
                            mm(r)
                        };
                        ui.selectable_value(&mut self.pin_raster, r, text);
                    }
                })
                .response
                .on_hover_text(
                    "Raster für Pins. 2,5 mm passt zum Blatt: Leitungen ohne Knick.\n\
                     Feiner (1,25 / 0,5 mm) für enge Pins: Leitungen verbinden sich weiter,\n\
                     bekommen aber kleine Knicke. Im Plan dafür heranzoomen.",
                );
        });
    }
}
