//! Stromkreise: Messwerte eintragen, Sicherungsplan und Prüfprotokoll ausgeben.

use super::*;
use modul_haus::ausdrucke;

impl ElektroCadApp {
    pub(crate) fn protokoll_zeigen(&mut self, ui: &mut egui::Ui) {
        if self.projekt.stromkreise.is_empty() {
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Sicherungsplan als PDF …")
                .on_hover_text("Zum Einkleben in den Verteiler")
                .clicked()
            {
                let b = ausdrucke::sicherungsplan(&self.projekt, &self.heute);
                self.mehr.protokoll_meldung = self.bilder_als_pdf(&b, "sicherungsplan");
            }
            if ui
                .button("Prüfprotokoll als PDF …")
                .on_hover_text("Leere Felder lassen sich von Hand ausfüllen")
                .clicked()
            {
                let b = ausdrucke::pruefprotokoll(&self.projekt, &self.heute);
                self.mehr.protokoll_meldung = self.bilder_als_pdf(&b, "pruefprotokoll");
            }
        });
        if let Some(m) = &self.mehr.protokoll_meldung {
            ui.label(m);
        }
        egui::CollapsingHeader::new("Messwerte für das Prüfprotokoll").show(ui, |ui| {
            self.messwerte(ui);
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "⚠ Messen und unterschreiben darf nur eine Elektrofachkraft. \
                 Die Hinweise ersetzen keine Beurteilung nach DIN VDE 0100-600.",
            );
        });
    }

    fn messwerte(&mut self, ui: &mut egui::Ui) {
        let mut fokus = false;
        let mut neu = None;
        egui::Grid::new("messwerte")
            .num_columns(7)
            .striped(true)
            .show(ui, |ui| {
                for t in [
                    "Kreis",
                    "R PE Ω",
                    "R ISO MΩ",
                    "Z S Ω",
                    "RCD ms",
                    "U B V",
                    "Bemerkung",
                ] {
                    ui.weak(t);
                }
                ui.end_row();
                for (i, k) in self.projekt.stromkreise.iter().enumerate() {
                    ui.label(&k.name).on_hover_text(&k.bezeichnung);
                    let mut m = k.messung.clone();
                    let mut anders = false;
                    for (text, breite) in [
                        (&mut m.r_pe, 55.0),
                        (&mut m.r_iso, 60.0),
                        (&mut m.z_s, 55.0),
                        (&mut m.rcd_ms, 55.0),
                        (&mut m.u_b, 50.0),
                        (&mut m.bemerkung, 180.0),
                    ] {
                        let f = ui.add_sized([breite, 20.0], egui::TextEdit::singleline(text));
                        fokus |= f.gained_focus();
                        anders |= f.changed();
                    }
                    ui.end_row();
                    if anders {
                        neu = Some((i, m));
                    }
                }
            });
        if fokus {
            self.verlauf.merken(&self.projekt);
        }
        if let Some((i, m)) = neu {
            self.projekt.stromkreise[i].messung = m;
            self.geaendert = true;
        }
        for h in self
            .projekt
            .stromkreise
            .iter()
            .flat_map(ausdrucke::hinweise)
        {
            ui.colored_label(ui.visuals().warn_fg_color, h);
        }
    }

    /// CSV-Datei wählen und einlesen (Klemmen oder Kabel). `None` = abgebrochen.
    pub(crate) fn csv_einlesen(
        &mut self,
        lesen: fn(&mut Projekt, &str) -> Result<modul_schrank::einlesen::Bericht, String>,
    ) -> Option<String> {
        let pfad = rfd::FileDialog::new()
            .add_filter("CSV", &["csv", "txt"])
            .pick_file()?;
        let text = match std::fs::read(&pfad) {
            Ok(b) => csv_text(&b),
            Err(e) => return Some(format!("Nicht lesbar: {e}")),
        };
        let vorher = self.projekt.clone();
        Some(match lesen(&mut self.projekt, &text) {
            Ok(b) => {
                if self.projekt != vorher {
                    self.verlauf.merken(&vorher);
                    self.geaendert = true;
                }
                let mut t = format!("{} neu, {} geändert.", b.neu, b.geaendert);
                if !b.fehler.is_empty() {
                    let erste: Vec<_> = b.fehler.iter().take(3).map(String::as_str).collect();
                    t.push_str(&format!(" {} Fehler: {}", b.fehler.len(), erste.join("; ")));
                }
                t
            }
            Err(e) => {
                self.projekt = vorher;
                format!("Nicht eingelesen: {e}")
            }
        })
    }
}

/// Text aus einer CSV-Datei. Excel auf Windows speichert oft kein UTF-8,
/// sondern Latin-1: dort ist jedes Byte genau ein Zeichen.
fn csv_text(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(t) => t.to_string(),
        Err(_) => b.iter().map(|b| *b as char).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excel_umlaute() {
        assert_eq!(csv_text("Länge".as_bytes()), "Länge");
        assert_eq!(csv_text(b"L\xe4nge"), "Länge");
    }
}
