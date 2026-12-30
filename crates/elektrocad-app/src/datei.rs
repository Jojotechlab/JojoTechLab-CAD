//! Datei: Neu, Öffnen, Speichern, Speichern unter (Projekt als JSON).
//!
//! Vor Neu, Öffnen und Beenden fragt das Programm, wenn ungespeicherte Änderungen da sind.

use std::path::{Path, PathBuf};

use eframe::egui;

use ecad_core::Projekt;
use ecad_editor::ProjektVerlauf;

/// Was soll nach der Frage "Änderungen speichern?" passieren?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vorhaben {
    Neu,
    Oeffnen,
    /// Bestimmte Datei öffnen (`DateiZustand::ziel`)
    Datei,
    /// Neues Projekt aus einer Vorlage (`DateiZustand::ziel`)
    Vorlage,
    /// Reiter schließen
    ReiterZu,
    /// Fenster schließen
    Beenden,
}

/// Zustand rund um die Projektdatei.
#[derive(Default)]
pub struct DateiZustand {
    /// Aktuelle Datei, `None` = noch nie gespeichert
    pub pfad: Option<PathBuf>,
    /// Datei für die automatische Sicherung, solange der Plan keinen Namen hat
    pub notname: Option<PathBuf>,
    /// Seit dem letzten Speichern geändert?
    pub ungespeichert: bool,
    /// Wartet auf Antwort "Änderungen speichern?"
    pub frage: Option<Vorhaben>,
    /// Ziel für `Vorhaben::Datei` und `Vorhaben::Vorlage`
    pub ziel: Option<PathBuf>,
    /// Frage ist beantwortet: Fenster darf zugehen
    pub beenden: bool,
    /// Letzte Meldung (Fehler oder "Gespeichert")
    pub meldung: Option<String>,
    /// Datei beobachten und neu laden (siehe `live`)
    pub live: crate::live::Live,
}

/// Leeres Projekt mit einem Blatt und allen eingebauten Symbolen.
pub fn leeres_projekt() -> Projekt {
    let mut p = Projekt::neu("Neues Projekt");
    for s in ecad_lib::grundsymbole() {
        // Namen sind im leeren Projekt frei
        let _ = p.symbol_hinzufuegen(s);
    }
    modul_haus::symbole_hinzufuegen(&mut p);
    p.blatt_anlegen("Blatt 1");
    p
}

/// Endung ".json" ergänzen, wenn sie fehlt.
pub fn mit_endung(pfad: PathBuf) -> PathBuf {
    if pfad
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        pfad
    } else {
        let mut s = pfad.into_os_string();
        s.push(".json");
        PathBuf::from(s)
    }
}

/// Dateiname für Titel und Meldungen.
pub fn kurzname(pfad: &Path) -> String {
    pfad.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| pfad.display().to_string())
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("JojoTechLab-CAD-Projekt", &["json"])
}

impl super::ElektroCadApp {
    /// Fenstertitel, z. B. "JojoTechLab CAD 1.0.0-beta.1 – haus.json *".
    pub(crate) fn titel(&self) -> String {
        let name = self
            .datei
            .pfad
            .as_deref()
            .map(kurzname)
            .unwrap_or_else(|| "unbenannt".into());
        let stern = if self.datei.ungespeichert { " *" } else { "" };
        format!("JojoTechLab CAD {} – {name}{stern}", ecad_core::VERSION)
    }

    /// Menü "Datei" im Kopf.
    pub(crate) fn datei_menue(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Datei", |ui| {
            if ui
                .add(egui::Button::new("Neu").shortcut_text("Strg+N"))
                .clicked()
            {
                self.vorhaben(Vorhaben::Neu);
                ui.close();
            }
            if ui
                .add(egui::Button::new("Öffnen …").shortcut_text("Strg+O"))
                .clicked()
            {
                self.vorhaben(Vorhaben::Oeffnen);
                ui.close();
            }
            if let Some(v) = self.zuletzt_menue(ui) {
                self.vorhaben(v);
            }
            if ui.button("In neuem Reiter öffnen …").clicked() {
                if let Some(p) = dialog().set_title("Projekt öffnen").pick_file() {
                    self.reiter_oeffnen(&p);
                }
                ui.close();
            }
            if ui.button("Neuer Plan in neuem Reiter").clicked() {
                self.reiter_neu();
                ui.close();
            }
            ui.separator();
            if ui
                .add(egui::Button::new("Speichern").shortcut_text("Strg+S"))
                .clicked()
            {
                self.speichern(false);
                ui.close();
            }
            if ui
                .add(egui::Button::new("Speichern unter …").shortcut_text("Strg+Umschalt+S"))
                .clicked()
            {
                self.speichern(true);
                ui.close();
            }
            ui.separator();
            if ui.button("Als PDF exportieren …").clicked() {
                self.pdf_exportieren();
                ui.close();
            }
            if ui.button("Exportieren (PNG, DXF, Englisch) …").clicked() {
                self.mehr.ausgabe.offen = true;
                ui.close();
            }
        });
    }

    /// Tastenkürzel Strg+N / Strg+O / Strg+S.
    pub(crate) fn datei_tasten(&mut self, ctx: &egui::Context) {
        let (n, o, s, umschalt) = ctx.input(|i| {
            let strg = i.modifiers.command;
            (
                strg && i.key_pressed(egui::Key::N),
                strg && i.key_pressed(egui::Key::O),
                strg && i.key_pressed(egui::Key::S),
                i.modifiers.shift,
            )
        });
        if n {
            self.vorhaben(Vorhaben::Neu);
        }
        if o {
            self.vorhaben(Vorhaben::Oeffnen);
        }
        if s {
            self.speichern(umschalt);
        }
    }

    /// Neu oder Öffnen: bei ungespeicherten Änderungen erst fragen.
    pub(crate) fn vorhaben(&mut self, v: Vorhaben) {
        if self.datei.ungespeichert {
            self.datei.frage = Some(v);
        } else {
            self.ausfuehren(v);
        }
    }

    /// Fenster soll zugehen (X, Alt+F4 …). `true` = noch nicht, erst fragen.
    pub(crate) fn schliessen_aufhalten(&mut self) -> bool {
        if self.datei.beenden || !self.datei.ungespeichert {
            // Andere Reiter mit Änderungen? Dorthin wechseln und fragen
            let Some(i) = self.reiter_ungespeichert() else {
                return false;
            };
            self.reiter_wechseln(i);
        }
        self.datei.frage = Some(Vorhaben::Beenden);
        true
    }

    /// Einmal pro Bild: Schließen aufhalten, wenn etwas nicht gespeichert ist.
    pub(crate) fn schliessen_pruefen(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.schliessen_aufhalten() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Fenster könnte minimiert oder verdeckt sein
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    pub(crate) fn ausfuehren(&mut self, v: Vorhaben) {
        match v {
            Vorhaben::Neu => {
                self.projekt_setzen(leeres_projekt(), None);
                self.datei.meldung = Some("Neues Projekt".into());
            }
            Vorhaben::Oeffnen => {
                if let Some(pfad) = dialog().set_title("Projekt öffnen").pick_file() {
                    self.oeffnen(&pfad);
                }
            }
            Vorhaben::Datei => {
                if let Some(pfad) = self.datei.ziel.take() {
                    self.oeffnen(&pfad);
                }
            }
            Vorhaben::Vorlage => {
                if let Some(pfad) = self.datei.ziel.take() {
                    self.aus_vorlage(&pfad);
                }
            }
            // Das Fenster schließt `datei_frage`
            Vorhaben::Beenden => {
                self.datei.beenden = true;
                if let Some(i) = self.reiter_ungespeichert() {
                    self.reiter_wechseln(i);
                    self.datei.frage = Some(Vorhaben::Beenden);
                }
            }
            Vorhaben::ReiterZu => self.reiter_schliessen(),
        }
    }

    /// Projekt aus einer Datei laden. Fehler landen in der Meldung.
    pub(crate) fn oeffnen(&mut self, pfad: &Path) {
        match ecad_format::laden(pfad) {
            Ok(mut p) => {
                if p.blaetter.is_empty() {
                    p.blatt_anlegen("Blatt 1");
                }
                self.projekt_setzen(p, Some(pfad.to_path_buf()));
                self.datei.live.gelesen(pfad);
                self.zuletzt_merken(pfad);
                self.sicherung_suchen();
                self.datei.meldung = Some(format!("Geöffnet: {}", kurzname(pfad)));
            }
            Err(e) => self.datei.meldung = Some(format!("{}: {e}", kurzname(pfad))),
        }
    }

    /// Speichern; `unter` = immer nach dem Namen fragen. Gibt `true` bei Erfolg.
    pub(crate) fn speichern(&mut self, unter: bool) -> bool {
        let pfad = match (&self.datei.pfad, unter) {
            (Some(p), false) => {
                // Von außen geändert (z. B. von Claude): nicht still überschreiben
                if self.datei.live.fremder_stand(p) {
                    self.datei.live.konflikt = Some(None);
                    return false;
                }
                p.clone()
            }
            _ => {
                let start = format!("{}.json", self.projekt.name.trim());
                match dialog()
                    .set_title("Projekt speichern")
                    .set_file_name(start)
                    .save_file()
                {
                    Some(p) => mit_endung(p),
                    None => return false,
                }
            }
        };
        match ecad_format::speichern(&self.projekt, &pfad) {
            Ok(()) => {
                // Sicherheitsnetz: eine widersprüchliche Datei ließe sich nicht mehr laden
                self.datei.meldung = Some(match self.projekt.pruefen().first() {
                    None => format!("Gespeichert: {}", pfad.display()),
                    Some(f) => format!(
                        "Achtung: gespeichert, aber der Plan hat einen Fehler und lässt sich so nicht öffnen: {f}"
                    ),
                });
                self.datei.live.gelesen(&pfad);
                self.zuletzt_merken(&pfad);
                // Sicherung vom alten Namen, dann vom neuen
                self.sicherung_loeschen();
                self.datei.pfad = Some(pfad);
                self.datei.ungespeichert = false;
                self.sicherung_loeschen();
                true
            }
            Err(e) => {
                self.datei.meldung = Some(format!("Fehler beim Speichern: {e}"));
                false
            }
        }
    }

    /// Anderes Projekt übernehmen: Auswahl, Verlauf und Ansicht zurücksetzen.
    pub(crate) fn projekt_setzen(&mut self, p: Projekt, pfad: Option<PathBuf>) {
        self.blatt = p.blaetter.first().map(|b| b.id).unwrap_or(self.blatt);
        self.projekt = p;
        self.fb.leeren();
        self.fb.an = false;
        self.pruefung.veraltet();
        self.verlauf = ProjektVerlauf::neu();
        self.auswahl = None;
        self.gruppe_leeren();
        self.mehr.einfuegen = None;
        self.mehr.simulation.beenden();
        self.alte_symbole_zaehlen();
        self.werkzeug = "Auswahl";
        self.ziehen = None;
        self.leitung_punkte.clear();
        self.eingepasst = false;
        self.datei.pfad = pfad;
        self.geaendert = false;
        self.neu_berechnen();
        self.datei.ungespeichert = false;
    }

    /// Ist die Frage beantwortet, das Fenster wirklich schließen.
    pub(crate) fn beenden_senden(&self, ctx: &egui::Context) {
        if self.datei.beenden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Fenster "Änderungen speichern?".
    pub(crate) fn datei_frage(&mut self, ctx: &egui::Context) {
        let Some(v) = self.datei.frage else {
            return;
        };
        let mut antwort: Option<u8> = None;
        egui::Window::new("Änderungen speichern?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Das Projekt hat Änderungen, die noch nicht gespeichert sind.");
                ui.horizontal(|ui| {
                    if ui.button("Speichern").clicked() {
                        antwort = Some(0);
                    }
                    if ui.button("Nicht speichern").clicked() {
                        antwort = Some(1);
                    }
                    if ui.button("Abbrechen").clicked() {
                        antwort = Some(2);
                    }
                });
            });
        match antwort {
            Some(0) => {
                self.datei.frage = None;
                if self.speichern(false) {
                    self.ausfuehren(v);
                } else if let Some(danach) = &mut self.datei.live.konflikt {
                    *danach = Some(v);
                }
            }
            Some(1) => {
                self.datei.frage = None;
                // Bewusst verworfen: auch keine Sicherung mehr
                self.sicherung_loeschen();
                self.ausfuehren(v);
            }
            Some(_) => {
                self.datei.frage = None;
                self.beenden_abbrechen();
            }
            None => {}
        }
        self.beenden_senden(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endung_wird_ergaenzt() {
        assert_eq!(mit_endung("plan".into()), PathBuf::from("plan.json"));
        assert_eq!(mit_endung("plan.JSON".into()), PathBuf::from("plan.JSON"));
        assert_eq!(mit_endung("a.b".into()), PathBuf::from("a.b.json"));
    }

    #[test]
    fn titel_zeigt_die_version() {
        let app = crate::ElektroCadApp::neu();
        let erwartet = format!("JojoTechLab CAD {} – unbenannt", ecad_core::VERSION);
        assert_eq!(app.titel(), erwartet);
    }

    #[test]
    fn schliessen_fragt_nur_bei_aenderungen() {
        let mut app = crate::ElektroCadApp::neu();
        assert!(!app.schliessen_aufhalten(), "nichts geändert: zu");
        app.neues_blatt();
        assert!(app.schliessen_aufhalten());
        assert_eq!(app.datei.frage, Some(Vorhaben::Beenden));
        // "Nicht speichern": jetzt darf das Fenster zugehen
        app.ausfuehren(Vorhaben::Beenden);
        assert!(!app.schliessen_aufhalten());
    }

    #[test]
    fn leeres_projekt_ist_gueltig_und_speicherbar() {
        let p = leeres_projekt();
        assert_eq!(p.blaetter.len(), 1);
        // Neue Projekte: A4 quer
        assert_eq!(p.blattformat, ecad_core::Blattformat::a4_quer());
        assert!(p.symbole.contains_key("schliesser"));
        assert!(p.symbole.contains_key("steckdose"));
        assert!(p.symbole.contains_key("led"));
        assert!(p.pruefen().is_empty());
        let pfad = std::env::temp_dir().join("elektrocad-leer-test.json");
        ecad_format::speichern(&p, &pfad).unwrap();
        assert_eq!(ecad_format::laden(&pfad).unwrap(), p);
        let _ = std::fs::remove_file(pfad);
    }
}
