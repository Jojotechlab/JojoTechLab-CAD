//! Fenster Platine → "Fertigungsdaten …" (Gerber, Bohrdatei, Listen in einen Ordner)
//! "KiCad-Datei …" (.kicad_pcb) und "3D (STEP) …" – beides z. B. für SolidCraft.

use std::path::PathBuf;

use eframe::egui;

use modul_platine::fertigung::{fertigungsdaten, schreiben};

/// Projektname als Dateiname (nur Buchstaben, Ziffern, - und _).
fn dateiname(name: &str) -> String {
    let n: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if n.is_empty() { "platine".into() } else { n }
}

/// Welcher Export-Knopf wurde geklickt?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Export {
    Fertigung,
    Kicad,
    Step,
}

/// Knöpfe und letzte Meldung in der Werkzeugzeile.
pub(crate) fn export_knopf(ui: &mut egui::Ui, meldung: Option<&String>) -> Option<Export> {
    let mut klick = None;
    if ui
        .button("Fertigungsdaten …")
        .on_hover_text("Gerber, Bohrdatei, Stückliste und Bestückungsliste in einen Ordner")
        .clicked()
    {
        klick = Some(Export::Fertigung);
    }
    if ui
        .button("KiCad-Datei …")
        .on_hover_text("Platine als .kicad_pcb speichern (KiCad, SolidCraft)")
        .clicked()
    {
        klick = Some(Export::Kicad);
    }
    if ui
        .button("3D (STEP) …")
        .on_hover_text("Platte und Bauteil-Körper als STEP (3D-CAD)")
        .clicked()
    {
        klick = Some(Export::Step);
    }
    if let Some(m) = meldung {
        ui.weak(m);
    }
    klick
}

impl super::ElektroCadApp {
    pub(crate) fn platine_export(&mut self, e: Export) {
        match e {
            Export::Fertigung => self.platine_exportieren(),
            Export::Kicad => self.platine_datei("kicad_pcb", "KiCad-Platine"),
            Export::Step => self.platine_datei("step", "STEP 3D"),
        }
    }

    /// Datei wählen und die Platine als .kicad_pcb oder .step speichern.
    fn platine_datei(&mut self, endung: &str, art: &str) {
        let Some(p) = &self.projekt.platine else {
            return;
        };
        let name = dateiname(&self.projekt.name);
        let inhalt = if endung == "step" {
            modul_platine::platine_3d::platine_step(p, &name)
        } else {
            modul_platine::kicad_pcb::kicad_pcb(&self.projekt, p)
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter(art, &[endung])
            .set_title(format!("Als {art} speichern"))
            .set_file_name(format!("{name}.{endung}"));
        if let Some(o) = self.datei.pfad.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(PathBuf::from(o));
        }
        let Some(mut ziel) = dialog.save_file() else {
            return;
        };
        if ziel.extension().is_none_or(|e| e != endung) {
            ziel.set_extension(endung);
        }
        let text = match std::fs::write(&ziel, inhalt) {
            Ok(()) => format!("{art} gespeichert: {}", ziel.display()),
            Err(e) => format!("Fehler beim Speichern: {e}"),
        };
        self.datei.meldung = Some(text.clone());
        self.platinen.export_meldung = Some(text);
    }

    /// Ordner wählen und alle Dateien schreiben.
    fn platine_exportieren(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Fertigungsdaten speichern (Ordner)");
        if let Some(o) = self.datei.pfad.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(PathBuf::from(o));
        }
        let Some(ordner) = dialog.pick_folder() else {
            return;
        };
        let name = dateiname(&self.projekt.name);
        let dateien = fertigungsdaten(&self.projekt, &name);
        let text = match schreiben(&dateien, &ordner) {
            Ok(()) => format!(
                "{} Dateien in {} gespeichert. Vor der Bestellung im Gerber-Betrachter prüfen.",
                dateien.len(),
                ordner.display()
            ),
            Err(e) => format!("Fehler beim Speichern: {e}"),
        };
        self.datei.meldung = Some(text.clone());
        self.platinen.export_meldung = Some(text);
    }
}

#[cfg(test)]
mod tests {
    use super::dateiname;

    #[test]
    fn sichere_dateinamen() {
        assert_eq!(dateiname("LED Blinker/1"), "LED-Blinker-1");
        assert_eq!(dateiname("  "), "platine");
        assert_eq!(dateiname("Prüf_1"), "Prüf_1");
    }
}
