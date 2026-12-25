//! `ecad pdf`: alle Blätter als PDF-Datei (eine Seite je Blatt).

use std::path::{Path, PathBuf};

use ecad_core::Projekt;

/// PDF-Daten für ein Projekt (Datum = heute).
pub fn pdf_daten(projekt: &Projekt) -> Vec<u8> {
    let heute = ecad_core::variablen::heute();
    let bilder =
        ecad_core::blattbild::alle_blattbilder(projekt, &heute, &modul_haus::ohne_anschlussnummern);
    ecad_io::pdf::pdf_erzeugen(&bilder, &projekt.name)
}

/// Plan laden und als PDF speichern. Ohne Ziel: gleicher Name mit ".pdf".
pub fn exportieren(plan: &Path, ziel: Option<&Path>) -> Result<String, String> {
    let projekt = super::laden(plan)?;
    if projekt.blaetter.is_empty() {
        return Err("Der Plan hat keine Blätter.".into());
    }
    let ziel: PathBuf = ziel.map_or_else(|| plan.with_extension("pdf"), Path::to_path_buf);
    std::fs::write(&ziel, pdf_daten(&projekt)).map_err(|e| format!("{}: {e}", ziel.display()))?;
    Ok(format!(
        "Gespeichert: {} ({} Blätter)\n",
        ziel.display(),
        projekt.blaetter.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_als_pdf_speichern() {
        let ordner = std::env::temp_dir().join(format!("ecad-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let plan = ordner.join("plan.json");
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        ecad_format::speichern(&p, &plan).unwrap();
        let aus = exportieren(&plan, None).unwrap();
        assert!(aus.contains("plan.pdf"), "{aus}");
        let daten = std::fs::read(ordner.join("plan.pdf")).unwrap();
        assert!(daten.starts_with(b"%PDF-"));
        // Kennzeichen aus dem Beispiel steht als Text im PDF
        assert!(
            daten
                .windows(4)
                .any(|w| w == b"(-S1" || w == b"(-E1" || w == b"(-K1")
        );
        let _ = std::fs::remove_dir_all(&ordner);
    }
}
