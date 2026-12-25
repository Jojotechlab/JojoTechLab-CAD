//! Fenster "Bausteine": fertige Grundschaltungen und eigene Schaltungsteile.

use std::path::PathBuf;

use super::*;
use ecad_format::makro::{self, Makro};
use modul_schrank::bausteine::{Baustein, bausteine};

#[derive(Default)]
pub(crate) struct MakroFenster {
    pub offen: bool,
    fertige: Vec<Baustein>,
    /// Eigene Bausteine aus dem Ordner. `None` = noch nicht gelesen
    eigene: Option<Vec<(Makro, PathBuf)>>,
    name: String,
    meldung: Option<String>,
    /// Wirklich löschen?
    loeschen: Option<PathBuf>,
}

impl ElektroCadApp {
    pub(crate) fn makro_fenster(&mut self, ctx: &egui::Context) {
        if !self.mehr.makros.offen {
            return;
        }
        let m = &mut self.mehr.makros;
        if m.fertige.is_empty() {
            m.fertige = bausteine();
        }
        if m.eigene.is_none() {
            m.eigene =
                Some(makro::makro_ordner().map_or(Vec::new(), |o| makro::makros_auflisten(&o)));
        }
        let mut offen = true;
        egui::Window::new("Bausteine")
            .open(&mut offen)
            .default_width(400.0)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| self.makros_zeigen(ui));
        self.mehr.makros.offen = offen;
    }

    fn makros_zeigen(&mut self, ui: &mut egui::Ui) {
        let mut setzen = None;
        let m = &mut self.mehr.makros;
        ui.strong("Fertige Schaltungen");
        for b in &m.fertige {
            ui.horizontal(|ui| {
                if ui.button("Einsetzen").clicked() {
                    setzen = Some(b.teil.clone());
                }
                ui.vertical(|ui| {
                    ui.label(b.name);
                    ui.weak(b.info);
                });
            });
        }
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ Nur Beispiele: Schutzgeräte, Querschnitte und Not-Halt legt eine Elektrofachkraft fest.",
        );
        ui.separator();
        ui.strong("Eigene Bausteine");
        let eigene = m.eigene.as_deref().unwrap_or_default();
        if eigene.is_empty() {
            ui.weak("Noch keine. Teile im Plan markieren, Namen eingeben, speichern.");
        }
        let mut weg = None;
        for (makro, pfad) in eigene {
            ui.horizontal(|ui| {
                if ui.button("Einsetzen").clicked() {
                    setzen = Some(makro.teil.clone());
                }
                ui.label(&makro.name);
                if m.loeschen.as_ref() == Some(pfad) {
                    if ui.button("Wirklich löschen").clicked() {
                        weg = Some(pfad.clone());
                    }
                } else if ui.small_button("x").on_hover_text("Löschen").clicked() {
                    m.loeschen = Some(pfad.clone());
                }
            });
        }
        if let Some(p) = weg {
            m.meldung = std::fs::remove_file(p)
                .err()
                .map(|e| format!("Löschen geht nicht: {e}"));
            m.loeschen = None;
            m.eigene = None;
        }
        ui.horizontal(|ui| {
            let feld = egui::TextEdit::singleline(&mut self.mehr.makros.name)
                .hint_text("Name")
                .desired_width(160.0);
            ui.add(feld);
            let name = !self.mehr.makros.name.trim().is_empty();
            let markiert = !self.auswahl_ids().is_empty();
            if ui
                .add_enabled(name && markiert, egui::Button::new("Markierung speichern"))
                .on_disabled_hover_text("Erst Teile markieren (Rahmen ziehen) und Namen eingeben")
                .clicked()
            {
                self.makro_speichern();
            }
        });
        if let Some(t) = &self.mehr.makros.meldung {
            ui.label(t);
        }
        if let Some(t) = setzen {
            self.einfuegen_beginnen(t);
        }
    }

    fn makro_speichern(&mut self) {
        let teil = self.auswahl_teilplan();
        let m = &mut self.mehr.makros;
        let Some(ordner) = makro::makro_ordner() else {
            m.meldung = Some("Kein Ordner gefunden.".into());
            return;
        };
        let neu = Makro {
            name: m.name.trim().to_string(),
            teil,
        };
        // Nie still überschreiben
        if neu.pfad_in(&ordner).exists() {
            m.meldung = Some("Diesen Namen gibt es schon.".into());
            return;
        }
        m.meldung = Some(match neu.speichern_in(&ordner) {
            Ok(_) => format!("Gespeichert: {}", neu.name),
            Err(e) => format!("Fehler: {e}"),
        });
        m.name.clear();
        m.eigene = None;
    }
}
