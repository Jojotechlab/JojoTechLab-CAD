//! Datei → "Als PDF exportieren …": alle Blätter in eine PDF-Datei.

use std::path::PathBuf;

impl super::ElektroCadApp {
    /// Nach dem Ziel fragen und alle Blätter als PDF speichern.
    pub(crate) fn pdf_exportieren(&mut self) {
        // Vorschlag: gleicher Ordner und Name wie das Projekt, Endung .pdf
        let (ordner, name) = match &self.datei.pfad {
            Some(p) => (
                p.parent().map(PathBuf::from),
                p.with_extension("pdf")
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            None => (None, format!("{}.pdf", self.projekt.name.trim())),
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_title("Als PDF exportieren")
            .set_file_name(name);
        if let Some(o) = ordner {
            dialog = dialog.set_directory(o);
        }
        let Some(mut ziel) = dialog.save_file() else {
            return;
        };
        if !ziel
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            ziel.set_extension("pdf");
        }
        let bilder = ecad_core::blattbild::alle_blattbilder(
            &self.projekt,
            &self.heute,
            &modul_haus::ohne_anschlussnummern,
        );
        let daten = ecad_io::pdf::pdf_erzeugen(&bilder, &self.projekt.name);
        self.datei.meldung = Some(match std::fs::write(&ziel, daten) {
            Ok(()) => format!(
                "PDF gespeichert: {} ({} Blätter)",
                ziel.display(),
                bilder.len()
            ),
            Err(e) => format!("PDF-Fehler: {e}"),
        });
    }
}
