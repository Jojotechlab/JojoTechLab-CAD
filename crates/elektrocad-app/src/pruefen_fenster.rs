//! Fenster "Prüfen & Berichte": alle Prüfregeln (Haus, Schrank, Kabel …),
//! Inhaltsverzeichnis und Gesamtbericht als Markdown-Datei.

use eframe::egui;

use ecad_cli::pruefen::{Befund, Stufe};

/// Zustand des Fensters.
pub struct PruefenFenster {
    pub offen: bool,
    /// Letztes Ergebnis (`None` = neu prüfen)
    befunde: Option<Vec<Befund>>,
    /// Welche Stufen gezeigt werden: Fehler, Warnung, Hinweis
    zeigen: [bool; 3],
    pub meldung: Option<String>,
}

impl PruefenFenster {
    pub fn neu() -> PruefenFenster {
        PruefenFenster {
            offen: std::env::var("ELEKTROCAD_PRUEFEN").is_ok(),
            befunde: None,
            zeigen: [true, true, true],
            meldung: None,
        }
    }

    /// Nach einer Änderung am Projekt: beim nächsten Zeigen neu prüfen.
    pub fn veraltet(&mut self) {
        self.befunde = None;
    }
}

impl super::ElektroCadApp {
    pub(crate) fn pruefen_fenster(&mut self, ctx: &egui::Context) {
        if !self.pruefung.offen {
            return;
        }
        let mut offen = true;
        egui::Window::new("Prüfen & Berichte")
            .open(&mut offen)
            .default_width(760.0)
            .show(ctx, |ui| self.pruefen_zeigen(ui));
        self.pruefung.offen = offen;
    }

    fn pruefen_zeigen(&mut self, ui: &mut egui::Ui) {
        if self.pruefung.befunde.is_none() {
            self.pruefung.befunde = Some(ecad_cli::pruefen::pruefen(&self.projekt));
        }
        let befunde = self.pruefung.befunde.clone().unwrap_or_default();
        let zahl = |s: Stufe| befunde.iter().filter(|b| b.stufe == s).count();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Neu prüfen").clicked() {
                self.pruefung.befunde = None;
            }
            let stufen = [
                (Stufe::Fehler, "Fehler"),
                (Stufe::Warnung, "Warnungen"),
                (Stufe::Hinweis, "Hinweise"),
            ];
            for (i, (s, name)) in stufen.into_iter().enumerate() {
                ui.checkbox(&mut self.pruefung.zeigen[i], format!("{} {name}", zahl(s)));
            }
            ui.separator();
            if ui
                .button("Bericht speichern (.md)")
                .on_hover_text("Alle Listen und die Prüfung in einer Markdown-Datei")
                .clicked()
            {
                self.pruefung.meldung = Some(self.bericht_speichern());
            }
        });
        if let Some(m) = &self.pruefung.meldung {
            ui.label(m);
        }
        ui.separator();
        let mut ziel = None;
        egui::ScrollArea::vertical()
            .id_salt("befunde")
            .max_height(300.0)
            .show(ui, |ui| {
                if befunde.is_empty() {
                    ui.label("Keine Befunde.");
                }
                for b in &befunde {
                    let i = match b.stufe {
                        Stufe::Fehler => 0,
                        Stufe::Warnung => 1,
                        Stufe::Hinweis => 2,
                    };
                    if !self.pruefung.zeigen[i] {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        let (text, farbe) = match b.stufe {
                            Stufe::Fehler => ("FEHLER", ui.visuals().error_fg_color),
                            Stufe::Warnung => ("Warnung", ui.visuals().warn_fg_color),
                            Stufe::Hinweis => ("Hinweis", ui.visuals().weak_text_color()),
                        };
                        ui.colored_label(farbe, text);
                        if let Some(n) = b.blatt
                            && ui
                                .link(format!("Blatt {n}"))
                                .on_hover_text("Zum Blatt")
                                .clicked()
                        {
                            ziel = Some(n);
                        }
                        ui.label(&b.text);
                    });
                }
            });
        ui.separator();
        ui.strong("Inhaltsverzeichnis");
        egui::Grid::new("inhalt")
            .striped(true)
            .num_columns(4)
            .show(ui, |ui| {
                for kopf in ["Blatt", "Name", "Geräte", "Leitungen"] {
                    ui.strong(kopf);
                }
                ui.end_row();
                let (_, wert) = ecad_cli::bericht::inhalt(&self.projekt);
                for z in wert["blaetter"].as_array().into_iter().flatten() {
                    let n = z["blatt"].as_u64().unwrap_or(0) as usize;
                    if ui.link(n.to_string()).clicked() {
                        ziel = Some(n);
                    }
                    ui.label(z["name"].as_str().unwrap_or(""));
                    ui.label(z["geraete"].to_string());
                    ui.label(z["leitungen"].to_string());
                    ui.end_row();
                }
            });
        if let Some(n) = ziel
            && let Some(b) = self.projekt.blaetter.get(n - 1)
        {
            self.blatt_wechseln(b.id);
        }
        ui.weak("Nur ein Hilfsmittel: Pläne für Anlagen und Schaltschränke prüft eine Elektrofachkraft.");
    }

    /// Gesamtbericht in den Export-Ordner schreiben.
    fn bericht_speichern(&self) -> String {
        let Some(ordner) = crate::stueckliste_fenster::export_ordner() else {
            return "Kein Ordner zum Speichern gefunden.".into();
        };
        let name = crate::stueckliste_fenster::dateiname(&self.projekt.name, "bericht")
            .replace(".csv", ".md");
        let pfad = ordner.join(name);
        let text = ecad_cli::bericht::gesamt(&self.projekt);
        match std::fs::create_dir_all(&ordner).and_then(|_| std::fs::write(&pfad, text)) {
            Ok(()) => format!("Gespeichert: {}", pfad.display()),
            Err(e) => format!("Fehler: {e}"),
        }
    }
}
