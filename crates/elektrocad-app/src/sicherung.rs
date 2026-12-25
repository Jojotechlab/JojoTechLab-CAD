//! Automatische Sicherung: alle zwei Minuten eine Kopie neben den Plan.
//!
//! ```text
//!  plan.json            ← ändert nur "Speichern"
//!  plan.json.sicherung  ← automatisch, nach dem Speichern gelöscht
//! ```
//!
//! Nach einem Absturz bietet das Programm beim Öffnen die Sicherung an.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;

const TAKT: Duration = Duration::from_secs(120);

#[derive(Default)]
pub(crate) struct Sicherung {
    /// Ordner für Pläne ohne Namen. `None` = Sicherung aus (Tests)
    pub ordner: Option<PathBuf>,
    zuletzt: Option<Instant>,
    /// Stand (Plan-Nummer) der letzten Sicherung
    stand: u64,
    /// Gefundene Sicherung, über die gefragt wird
    pub frage: Option<PathBuf>,
}

/// Sicherungs-Datei zu einem Plan.
fn pfad_zu(plan: Option<&Path>, ordner: &Path) -> PathBuf {
    match plan {
        Some(p) => {
            let mut s = p.as_os_str().to_owned();
            s.push(".sicherung");
            s.into()
        }
        None => ordner.join("unbenannt.sicherung"),
    }
}

impl ElektroCadApp {
    fn sicherungs_pfad(&self) -> Option<PathBuf> {
        let ordner = self.mehr.sicherung.ordner.as_deref()?;
        match (&self.datei.pfad, &self.datei.notname) {
            (None, Some(n)) => Some(n.clone()),
            (pfad, _) => Some(pfad_zu(pfad.as_deref(), ordner)),
        }
    }

    /// Eigene Sicherungs-Datei für einen weiteren Plan ohne Namen.
    pub(crate) fn neuer_notname(&self) -> Option<PathBuf> {
        let ordner = self.mehr.sicherung.ordner.as_deref()?;
        let seit = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let nr = seit.map_or(0, |d| d.as_millis());
        Some(ordner.join(format!("unbenannt-{nr}.sicherung")))
    }

    /// Bevor ein Reiter in den Hintergrund geht.
    pub(crate) fn sichern_vor_wechsel(&mut self) {
        if self.datei.ungespeichert {
            self.jetzt_sichern();
        }
    }

    /// Start: Sicherung eines Plans ohne Namen aus einem anderen Reiter?
    fn notnamen_suchen(&self) -> Option<PathBuf> {
        let ordner = self.mehr.sicherung.ordner.as_deref()?;
        let mut liste: Vec<PathBuf> = std::fs::read_dir(ordner)
            .ok()?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| {
                let n = p.file_name().unwrap_or_default().to_string_lossy();
                n.starts_with("unbenannt-") && n.ends_with(".sicherung")
            })
            .collect();
        liste.sort();
        liste.into_iter().next()
    }

    /// Einmal pro Bild: nach zwei Minuten mit neuen Änderungen sichern.
    pub(crate) fn sichern_pruefen(&mut self, ctx: &egui::Context) {
        if self.mehr.sicherung.ordner.is_none() || !self.datei.ungespeichert {
            self.mehr.sicherung.zuletzt = None;
            return;
        }
        let seit = *self.mehr.sicherung.zuletzt.get_or_insert_with(Instant::now);
        ctx.request_repaint_after(TAKT.saturating_sub(seit.elapsed()));
        if seit.elapsed() >= TAKT && self.mehr.sicherung.stand != self.plan_nr {
            self.jetzt_sichern();
        }
    }

    fn jetzt_sichern(&mut self) {
        self.mehr.sicherung.zuletzt = Some(Instant::now());
        self.mehr.sicherung.stand = self.plan_nr;
        // Solange die Frage offen ist, die alte Sicherung nicht überschreiben
        if self.mehr.sicherung.frage.is_some() {
            return;
        }
        let Some(pfad) = self.sicherungs_pfad() else {
            return;
        };
        if let Some(o) = pfad.parent() {
            let _ = std::fs::create_dir_all(o);
        }
        if let Err(e) = ecad_format::speichern(&self.projekt, &pfad) {
            self.datei.meldung = Some(format!("Automatische Sicherung geht nicht: {e}"));
        }
    }

    /// Gespeichert oder bewusst verworfen: Sicherung löschen.
    pub(crate) fn sicherung_loeschen(&mut self) {
        if self.mehr.sicherung.frage.is_none()
            && let Some(p) = self.sicherungs_pfad()
        {
            let _ = std::fs::remove_file(p);
        }
    }

    /// Nach dem Öffnen (oder Start): Gibt es eine Sicherung, die neuer ist als der Plan?
    pub(crate) fn sicherung_suchen(&mut self) {
        let Some(s) = self.sicherungs_pfad() else {
            return;
        };
        let zeit = |p: &Path| live::aenderungszeit(p);
        let neuer = match (&self.datei.pfad, zeit(&s)) {
            (_, None) => false,
            (Some(p), Some(z)) => zeit(p).is_none_or(|plan| z > plan),
            (None, Some(_)) => true,
        };
        self.mehr.sicherung.frage = neuer.then_some(s);
        // Nur beim Start, nicht mitten in der Arbeit mit mehreren Reitern
        if self.datei.pfad.is_none()
            && self.datei.notname.is_none()
            && self.mehr.sicherung.frage.is_none()
        {
            self.datei.notname = self.notnamen_suchen();
            self.mehr.sicherung.frage = self.datei.notname.clone();
        }
    }

    pub(crate) fn sicherung_frage(&mut self, ctx: &egui::Context) {
        let Some(pfad) = self.mehr.sicherung.frage.clone() else {
            return;
        };
        if self.programm_fenster.frage.is_some() {
            return;
        }
        let mut antwort = None;
        egui::Window::new("Sicherung gefunden")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Beim letzten Mal wurde nicht alles gespeichert.");
                ui.label("Es gibt eine automatische Sicherung, die neuer ist.");
                ui.horizontal(|ui| {
                    if ui.button("Sicherung laden").clicked() {
                        antwort = Some(true);
                    }
                    if ui.button("Verwerfen").clicked() {
                        antwort = Some(false);
                    }
                });
            });
        match antwort {
            Some(true) => self.sicherung_laden(&pfad),
            Some(false) => {
                self.mehr.sicherung.frage = None;
                let _ = std::fs::remove_file(pfad);
            }
            None => {}
        }
    }

    fn sicherung_laden(&mut self, sicherung: &Path) {
        self.mehr.sicherung.frage = None;
        match ecad_format::laden(sicherung) {
            Ok(p) => {
                let pfad = self.datei.pfad.clone();
                self.projekt_setzen(p, pfad);
                // Der Plan selbst ist noch der alte Stand
                self.datei.ungespeichert = true;
                self.datei.meldung = Some("Sicherung geladen. Bitte speichern.".into());
            }
            Err(e) => self.datei.meldung = Some(format!("Sicherung nicht lesbar: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sichern_finden_laden() {
        let ordner = std::env::temp_dir().join(format!("ecad-sicher-{}", std::process::id()));
        let mut app = ElektroCadApp::neu();
        app.mehr.sicherung.ordner = Some(ordner.clone());
        app.neues_blatt();
        app.neu_berechnen();
        app.jetzt_sichern();
        let blaetter = app.projekt.blaetter.len();

        let mut neu = ElektroCadApp::neu();
        neu.mehr.sicherung.ordner = Some(ordner.clone());
        neu.sicherung_suchen();
        let pfad = neu
            .mehr
            .sicherung
            .frage
            .clone()
            .expect("Sicherung gefunden");
        neu.sicherung_laden(&pfad);
        assert_eq!(neu.projekt.blaetter.len(), blaetter);
        assert!(neu.datei.ungespeichert);
        neu.sicherung_loeschen();
        neu.sicherung_suchen();
        assert!(neu.mehr.sicherung.frage.is_none());
        std::fs::remove_dir_all(&ordner).unwrap();
    }
}
