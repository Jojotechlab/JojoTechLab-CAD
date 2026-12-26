//! Eigenschaften eines Bauteils: Anschlussnummern nur für dieses Teil ändern.

use super::*;

impl ElektroCadApp {
    /// Eingabefelder mit den Nummern des markierten Bauteils füllen.
    pub(crate) fn anschluss_texte_fuellen(&mut self) {
        self.anschluss_texte = match self.auswahl {
            Some(Treffer::Bauteil(id)) => self
                .projekt
                .bauteil_nach_id(id)
                .map(|t| {
                    self.projekt
                        .pins_von(t)
                        .iter()
                        .map(|p| p.to_string())
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
    }

    /// Zeile "Anschlüsse" in den Eigenschaften.
    pub(crate) fn anschluss_felder(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(t) = self.projekt.bauteil_nach_id(id) else {
            return;
        };
        let Some(s) = self.projekt.symbole.get(&t.symbol) else {
            return;
        };
        // Nur wo die Nummern auch im Plan stehen
        if matches!(s.art, SymbolArt::Klemme | SymbolArt::Unterbrechung)
            || modul_haus::ohne_anschlussnummern(&t.symbol)
            || s.pins.len() != self.anschluss_texte.len()
        {
            return;
        }
        let symbol_pins: Vec<String> = s.pins.iter().map(|p| p.nummer.clone()).collect();
        let jetzt: Vec<String> = s.pins.iter().map(|p| t.pin_nummer(p).to_string()).collect();
        let eigene = !t.anschluesse.is_empty();
        ui.label("Anschlüsse")
            .on_hover_text("Nummern nur an diesem Bauteil, z. B. 23/24");
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                for (text, pin) in self.anschluss_texte.iter_mut().zip(&symbol_pins) {
                    ui.add(egui::TextEdit::singleline(text).desired_width(32.0))
                        .on_hover_text(format!("Im Symbol: {pin}"));
                }
            });
            ui.horizontal(|ui| {
                let neu = self.anschluss_texte != jetzt;
                if ui
                    .add_enabled(neu, egui::Button::new("Übernehmen"))
                    .clicked()
                {
                    let nummern = symbol_pins
                        .iter()
                        .cloned()
                        .zip(self.anschluss_texte.iter().cloned())
                        .collect();
                    self.anschluesse_uebernehmen(id, &nummern);
                }
                if eigene && ui.button("Wie im Symbol").clicked() {
                    self.anschluesse_uebernehmen(id, &BTreeMap::new());
                }
            });
        });
        ui.end_row();
    }

    fn anschluesse_uebernehmen(&mut self, id: Id, nummern: &BTreeMap<String, String>) {
        let vorher = self.projekt.clone();
        match self.projekt.anschluesse_setzen(id, nummern) {
            Ok(()) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                self.bearbeiten_meldung = None;
                self.anschluss_texte_fuellen();
            }
            Err(e) => self.bearbeiten_meldung = Some(e.to_string()),
        }
    }

    /// Kennzeichen aus dem Eingabefeld übernehmen.
    pub(crate) fn kennzeichen_uebernehmen(&mut self, id: Id) {
        let vorher = self.projekt.clone();
        let text = self.kennzeichen_text.clone();
        // Haus: Das Gegenstück im anderen Plan heißt danach auch so
        let neu = if self.mehr.verknuepfung.nur_hier {
            let p = &mut self.projekt;
            p.kennzeichen_aendern_mit_nummern(id, &text)
                .map(|nummern| ecad_core::Umbenannt {
                    nummern,
                    mitgegangen: 0,
                })
        } else {
            self.projekt.kennzeichen_aendern_verknuepft(id, &text)
        };
        match neu {
            Ok(neu) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                self.anschluss_texte_fuellen();
                self.bearbeiten_meldung = neu.nummern.map(|n| {
                    format!("Nummern waren belegt. Der Kontakt hat jetzt {n}. Bitte mit dem echten Gerät vergleichen.")
                });
            }
            Err(e) => self.bearbeiten_meldung = Some(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zweiter_kontakt_am_schuetz() {
        let mut app = ElektroCadApp::neu();
        let b = app.projekt.blatt_anlegen("Test");
        app.blatt = b;
        let mut id = Id(0);
        for (k, x) in [("-K90", 50), ("-K91", 80)] {
            let lage = ecad_core::Lage::bei(Punkt::mm(x, 50));
            id = app
                .projekt
                .bauteil_setzen(b, "schliesser", k, lage)
                .unwrap();
        }
        app.auswahl = Some(Treffer::Bauteil(id));
        app.auswahl_geaendert();
        assert_eq!(app.anschluss_texte, ["13", "14"]);
        app.kennzeichen_text = "-K90".into();
        app.kennzeichen_uebernehmen(id);
        assert_eq!(app.anschluss_texte, ["23", "24"]);
        assert!(app.bearbeiten_meldung.as_ref().unwrap().contains("23/24"));
        // Belegte Nummer: Meldung, Plan bleibt
        let vorher = app.projekt.clone();
        app.anschluesse_uebernehmen(id, &BTreeMap::new());
        assert_eq!(app.projekt, vorher);
        assert!(app.bearbeiten_meldung.as_ref().unwrap().contains("13"));
    }
}
