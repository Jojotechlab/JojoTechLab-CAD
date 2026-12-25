//! Datei-Menü: zuletzt geöffnete Projekte und Projekt-Vorlagen.

use std::path::{Path, PathBuf};

use super::*;
use datei::{Vorhaben, kurzname};
use ecad_format::letzte;

impl ElektroCadApp {
    fn zuletzt_liste(&self) -> Option<PathBuf> {
        self.programm_fenster
            .pfad
            .as_deref()
            .map(letzte::listen_pfad)
    }

    pub(crate) fn zuletzt_laden(&mut self) {
        if let Some(l) = self.zuletzt_liste() {
            self.mehr.zuletzt = letzte::lesen(&l);
        }
    }

    pub(crate) fn zuletzt_merken(&mut self, pfad: &Path) {
        if let Some(l) = self.zuletzt_liste()
            && let Ok(v) = letzte::merken(&l, pfad)
        {
            self.mehr.zuletzt = v;
        }
    }

    /// Untermenüs im Datei-Menü. Gibt zurück, was passieren soll.
    pub(crate) fn zuletzt_menue(&mut self, ui: &mut egui::Ui) -> Option<Vorhaben> {
        let mut ziel = None;
        ui.add_enabled_ui(!self.mehr.zuletzt.is_empty(), |ui| {
            ui.menu_button("Zuletzt geöffnet", |ui| {
                for p in &self.mehr.zuletzt {
                    let da = p.exists();
                    let knopf = ui.add_enabled(da, egui::Button::new(kurzname(p)));
                    if knopf.on_hover_text(p.display().to_string()).clicked() {
                        ziel = Some((p.clone(), Vorhaben::Datei));
                        ui.close();
                    }
                }
            });
        });
        ui.menu_button("Neu aus Vorlage", |ui| {
            let ordner = letzte::projektvorlagen_ordner();
            let liste = ordner.map(|o| letzte::projektvorlagen(&o));
            let liste = liste.unwrap_or_default();
            if liste.is_empty() {
                ui.weak("Noch keine Vorlage.");
            }
            for p in liste {
                let name = p.file_stem().map(|n| n.to_string_lossy().into_owned());
                if ui.button(name.unwrap_or_default()).clicked() {
                    ziel = Some((p, Vorhaben::Vorlage));
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .button("Dieses Projekt als Vorlage speichern")
                .on_hover_text("Name = Projektname. Danach unter „Neu aus Vorlage“.")
                .clicked()
            {
                self.als_projektvorlage();
                ui.close();
            }
        });
        let (pfad, v) = ziel?;
        self.datei.ziel = Some(pfad);
        Some(v)
    }

    fn als_projektvorlage(&mut self) {
        let Some(ordner) = letzte::projektvorlagen_ordner() else {
            self.datei.meldung = Some("Kein Ordner für Vorlagen gefunden.".into());
            return;
        };
        let name = vorlage::dateiname(&self.projekt.name);
        let pfad = ordner.join(format!("{name}.json"));
        if pfad.exists() {
            self.datei.meldung = Some(format!(
                "Vorlage „{name}“ gibt es schon. Bitte den Projektnamen ändern."
            ));
            return;
        }
        let ok = std::fs::create_dir_all(&ordner)
            .map_err(|e| e.to_string())
            .and_then(|()| ecad_format::speichern(&self.projekt, &pfad).map_err(|e| e.to_string()));
        self.datei.meldung = Some(match ok {
            Ok(()) => format!("Vorlage gespeichert: {}", pfad.display()),
            Err(e) => format!("Vorlage nicht gespeichert: {e}"),
        });
    }

    /// Neues Projekt mit dem Inhalt einer Vorlage, noch ohne Dateinamen.
    pub(crate) fn aus_vorlage(&mut self, pfad: &Path) {
        match ecad_format::laden(pfad) {
            Ok(p) => {
                self.projekt_setzen(p, None);
                self.datei.meldung = Some(format!("Neu aus Vorlage: {}", kurzname(pfad)));
            }
            Err(e) => self.datei.meldung = Some(format!("Vorlage nicht lesbar: {e}")),
        }
    }
}
