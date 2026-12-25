//! Pfade prüfen: Mit `--ordner` darf der Server nur Dateien in diesem
//! Ordner lesen und schreiben. Ohne `--ordner` gilt jeder Pfad.

use std::path::{Component, Path, PathBuf};

/// Pfad-Regel des Servers.
#[derive(Debug, Clone, Default)]
pub struct Pfade {
    /// Erlaubter Ordner (absolut). `None` = alles erlaubt.
    pub ordner: Option<PathBuf>,
}

impl Pfade {
    /// Regel mit erlaubtem Ordner. Relativer Ordner wird absolut gemacht.
    pub fn mit_ordner(ordner: &Path) -> Pfade {
        let absolut = if ordner.is_absolute() {
            ordner.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|d| d.join(ordner))
                .unwrap_or_else(|_| ordner.to_path_buf())
        };
        Pfade {
            ordner: Some(normalisieren(&absolut)),
        }
    }

    /// Pfad aus einer Werkzeug-Angabe auflösen.
    /// Relativ = zum Ordner. Außerhalb des Ordners = Fehler.
    pub fn aufloesen(&self, angabe: &str) -> Result<PathBuf, String> {
        if angabe.trim().is_empty() {
            return Err("Dateiname fehlt".into());
        }
        let p = Path::new(angabe);
        match &self.ordner {
            None => Ok(p.to_path_buf()),
            Some(o) => {
                let ganz = normalisieren(&o.join(p));
                if ganz.starts_with(o) && echt_im_ordner(&ganz, o) {
                    Ok(ganz)
                } else {
                    Err(format!(
                        "{angabe}: liegt außerhalb des erlaubten Ordners {}",
                        o.display()
                    ))
                }
            }
        }
    }
}

/// Führt eine Verknüpfung (Symlink) aus dem Ordner heraus? Geprüft wird der
/// Teil des Pfads, den es schon gibt; der Rest kann keine Verknüpfung sein.
fn echt_im_ordner(ganz: &Path, ordner: &Path) -> bool {
    let vorhanden = ganz.ancestors().find(|p| p.symlink_metadata().is_ok());
    // Ordner selbst fehlt noch: dann gibt es darin auch keine Verknüpfung
    let Some(v) = vorhanden.filter(|v| v.starts_with(ordner)) else {
        return true;
    };
    match (v.canonicalize(), ordner.canonicalize()) {
        (Ok(v), Ok(o)) => v.starts_with(o),
        // z. B. Verknüpfung ins Leere: lieber ablehnen
        _ => false,
    }
}

/// "." und ".." entfernen, ohne das Dateisystem zu fragen
/// (die Datei muss noch nicht existieren).
fn normalisieren(p: &Path) -> PathBuf {
    let mut aus = PathBuf::new();
    for teil in p.components() {
        match teil {
            Component::CurDir => {}
            Component::ParentDir => {
                aus.pop();
            }
            andere => aus.push(andere.as_os_str()),
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regel() -> (Pfade, PathBuf) {
        let o = std::env::temp_dir().join("ecad-mcp-pfade");
        (Pfade::mit_ordner(&o), normalisieren(&o))
    }

    #[test]
    fn ohne_ordner_alles_erlaubt() {
        let p = Pfade::default();
        assert_eq!(
            p.aufloesen("../a.json").unwrap(),
            PathBuf::from("../a.json")
        );
    }

    #[test]
    fn relativ_zum_ordner() {
        let (r, o) = regel();
        assert_eq!(r.aufloesen("plan.json").unwrap(), o.join("plan.json"));
        assert_eq!(r.aufloesen("x/../plan.json").unwrap(), o.join("plan.json"));
    }

    #[test]
    fn ausbruch_verboten() {
        let (r, _) = regel();
        assert!(r.aufloesen("../geheim.json").is_err());
        assert!(r.aufloesen("a/../../geheim.json").is_err());
        assert!(r.aufloesen("").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn verknuepfung_nach_draussen_verboten() {
        use std::os::unix::fs::symlink;
        let basis = std::env::temp_dir().join(format!("ecad-mcp-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&basis);
        let (innen, aussen) = (basis.join("innen"), basis.join("aussen"));
        std::fs::create_dir_all(&innen).unwrap();
        std::fs::create_dir_all(&aussen).unwrap();
        std::fs::write(aussen.join("geheim.json"), "x").unwrap();
        std::fs::write(innen.join("plan.json"), "x").unwrap();
        symlink(&aussen, innen.join("ordner")).unwrap();
        symlink(aussen.join("geheim.json"), innen.join("datei.json")).unwrap();
        symlink(aussen.join("neu.json"), innen.join("leer.json")).unwrap();
        symlink(innen.join("plan.json"), innen.join("ok.json")).unwrap();
        let r = Pfade::mit_ordner(&innen);
        for schlecht in [
            "ordner/geheim.json",
            "ordner/neu.json",
            "datei.json",
            "leer.json",
        ] {
            assert!(r.aufloesen(schlecht).is_err(), "{schlecht}");
        }
        for gut in ["plan.json", "neu.json", "unter/neu.json", "ok.json"] {
            assert!(r.aufloesen(gut).is_ok(), "{gut}");
        }
        std::fs::remove_dir_all(&basis).unwrap();
    }

    #[test]
    fn absolut_im_ordner_erlaubt() {
        let (r, o) = regel();
        let innen = o.join("unter").join("p.json");
        assert_eq!(r.aufloesen(innen.to_str().unwrap()).unwrap(), innen);
        let aussen = std::env::temp_dir().join("anderswo.json");
        assert!(r.aufloesen(aussen.to_str().unwrap()).is_err());
    }
}
