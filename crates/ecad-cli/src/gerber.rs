//! `ecad gerber`, `ecad kicad-pcb`, `ecad step`: Ausgaben der Platine.

use std::path::{Path, PathBuf};

use modul_platine::fertigung::{fertigungsdaten, schreiben};

/// Dateiname ohne Endung, sonst "platine".
fn stamm(plan: &Path) -> String {
    plan.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "platine".into())
}

/// Plan laden, Fertigungsdaten schreiben. Ohne Ordner: "<plan>-fertigung" daneben.
pub fn exportieren(plan: &Path, ordner: Option<&Path>) -> Result<String, String> {
    let projekt = super::laden(plan)?;
    if projekt.platine.is_none() {
        return Err("Der Plan hat noch keine Platine (erst übernehmen).".into());
    }
    let name = stamm(plan);
    let ordner: PathBuf = ordner.map_or_else(
        || plan.with_file_name(format!("{name}-fertigung")),
        Path::to_path_buf,
    );
    let dateien = fertigungsdaten(&projekt, &name);
    schreiben(&dateien, &ordner).map_err(|e| format!("{}: {e}", ordner.display()))?;
    let mut t = format!(
        "Gespeichert in {} ({} Dateien):\n",
        ordner.display(),
        dateien.len()
    );
    for d in &dateien {
        t.push_str(&format!("  {:<28} {}\n", d.name, d.was));
    }
    t.push_str("Vor der Bestellung im Gerber-Betrachter des Herstellers prüfen.\n");
    Ok(t)
}

/// Platine als KiCad-Datei. Ohne Ziel: gleicher Name mit ".kicad_pcb".
pub fn kicad_pcb(plan: &Path, ziel: Option<&Path>) -> Result<String, String> {
    let projekt = super::laden(plan)?;
    let Some(p) = &projekt.platine else {
        return Err("Der Plan hat noch keine Platine (erst übernehmen).".into());
    };
    let ziel: PathBuf = ziel.map_or_else(|| plan.with_extension("kicad_pcb"), Path::to_path_buf);
    std::fs::write(&ziel, modul_platine::kicad_pcb::kicad_pcb(&projekt, p))
        .map_err(|e| format!("{}: {e}", ziel.display()))?;
    Ok(format!(
        "Gespeichert: {} ({} Bauteile, {} Bahnen, {} Vias)\n",
        ziel.display(),
        p.teile.len(),
        p.bahnen.len(),
        p.vias.len()
    ))
}

/// Platine als 3D-Modell (STEP). Ohne Ziel: gleicher Name mit ".step".
pub fn step(plan: &Path, ziel: Option<&Path>) -> Result<String, String> {
    let projekt = super::laden(plan)?;
    let Some(p) = &projekt.platine else {
        return Err("Der Plan hat noch keine Platine (erst übernehmen).".into());
    };
    let ziel: PathBuf = ziel.map_or_else(|| plan.with_extension("step"), Path::to_path_buf);
    let text = modul_platine::platine_3d::platine_step(p, &stamm(plan));
    std::fs::write(&ziel, text).map_err(|e| format!("{}: {e}", ziel.display()))?;
    Ok(format!(
        "Gespeichert: {} (Platte + {} Bauteil-Körper)\n",
        ziel.display(),
        p.teile.len()
    ))
}
