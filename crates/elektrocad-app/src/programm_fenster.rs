//! Frage beim ersten Start und Fenster "Einstellungen" (Module und Stufe).

use super::*;
use ecad_format::aussehen::{Aussehen, Thema};
use ecad_format::programm::{Module, Programm, Stufe, einstellungen_pfad};

/// Zustand rund um die Programm-Einstellungen.
#[derive(Default)]
pub(crate) struct ProgrammFenster {
    /// Fenster "Einstellungen" offen?
    pub offen: bool,
    /// Erster Start: Auswahl, die noch nicht bestätigt ist
    pub frage: Option<Programm>,
    /// Hier wird gespeichert (None = nirgends, z. B. in Tests)
    pub pfad: Option<std::path::PathBuf>,
}

/// Vorschlag beim ersten Start: noch kein Modul gewählt.
const START_WAHL: Programm = Programm {
    stufe: Stufe::Einsteiger,
    module: Module {
        haus: false,
        schrank: false,
        platine: false,
    },
    aussehen: Aussehen::WEISS,
};

fn modul_text(m: Modul) -> &'static str {
    match m {
        Modul::Haus => "Hausinstallation, Hobby, Basteln",
        Modul::Schaltschrank => "Steuerungen, Motoren, Klemmen, Industrie",
        Modul::Platine => "Leiterplatten entwerfen",
    }
}

fn stufe_text(s: Stufe) -> &'static str {
    match s {
        Stufe::Einsteiger => "Nur das Wichtigste: Symbole, Leitungen, Speichern",
        Stufe::Fortgeschritten => "Dazu Bauteile, Stückliste, Stromkreise, Symbol-Editor",
        Stufe::Profi => "Alles, auch Klemmenplan, Querverweise, Prüfen",
    }
}

/// Auswahl zeichnen (für Frage und Einstellungen gleich).
/// `eins_bleibt_an`: das letzte Modul lässt sich nicht ausschalten.
fn auswahl(ui: &mut egui::Ui, p: &mut Programm, eins_bleibt_an: bool) {
    ui.strong("Was machst du?");
    let anzahl = Modul::ALLE.iter().filter(|m| m.an(&p.module)).count();
    egui::Grid::new("module_wahl")
        .num_columns(2)
        .show(ui, |ui| {
            for m in Modul::ALLE {
                let letztes = eins_bleibt_an && anzahl == 1 && m.an(&p.module);
                ui.add_enabled(
                    !letztes,
                    egui::Checkbox::new(m.schalter(&mut p.module), m.name()),
                )
                .on_disabled_hover_text("Mindestens ein Modul bleibt an.");
                ui.weak(modul_text(m));
                ui.end_row();
            }
        });
    ui.add_space(10.0);
    ui.strong("Wie viel Erfahrung hast du?");
    egui::Grid::new("stufe_wahl").num_columns(2).show(ui, |ui| {
        for s in Stufe::ALLE {
            ui.radio_value(&mut p.stufe, s, s.name());
            ui.weak(stufe_text(s));
            ui.end_row();
        }
    });
    ui.add_space(10.0);
}

/// Fenster hell/dunkel und Farben des Blatts.
fn farben(ui: &mut egui::Ui, a: &mut Aussehen) {
    ui.strong("Farben");
    egui::Grid::new("farben").num_columns(2).show(ui, |ui| {
        ui.label("Fenster");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut a.thema, Thema::System, "Wie System");
            ui.selectable_value(&mut a.thema, Thema::Hell, "Hell");
            ui.selectable_value(&mut a.thema, Thema::Dunkel, "Dunkel");
        });
        ui.end_row();
        ui.label("Blatt");
        ui.horizontal(|ui| {
            for (name, papier, linien, raster) in Aussehen::BLAETTER {
                let an = (a.papier, a.linien, a.raster) == (papier, linien, raster);
                if ui.selectable_label(an, name).clicked() {
                    (a.papier, a.linien, a.raster) = (papier, linien, raster);
                }
            }
        });
        ui.end_row();
        ui.label("Eigene");
        ui.horizontal(|ui| {
            for (name, f) in [
                ("Papier", &mut a.papier),
                ("Linien", &mut a.linien),
                ("Raster", &mut a.raster),
            ] {
                ui.color_edit_button_srgb(f);
                ui.label(name);
            }
        });
        ui.end_row();
    });
    ui.weak("PDF bleibt immer schwarz auf weiß.");
    ui.add_space(10.0);
}

impl ElektroCadApp {
    /// Einstellungen beim Programmstart laden. Gibt es noch keine: fragen.
    pub(crate) fn programm_laden(&mut self) {
        self.programm_laden_von(einstellungen_pfad());
        // Erst jetzt gibt es einen Ordner für Sicherungen und die Liste "Zuletzt"
        let ordner = self
            .programm_fenster
            .pfad
            .as_deref()
            .and_then(|p| p.parent());
        self.mehr.sicherung.ordner = ordner.map(|p| p.to_path_buf());
        self.zuletzt_laden();
        self.sicherung_suchen();
    }

    fn programm_laden_von(&mut self, pfad: Option<std::path::PathBuf>) {
        let geladen = pfad.as_deref().map(Programm::laden);
        self.programm_fenster.pfad = pfad;
        match geladen {
            Some(Ok(Some(p))) => self.programm_setzen(p),
            Some(Err(e)) => {
                self.datei.meldung = Some(format!("Einstellungen nicht lesbar: {e}"));
                self.programm_fenster.frage = Some(START_WAHL);
            }
            _ => self.programm_fenster.frage = Some(START_WAHL),
        }
    }

    /// Einstellungen übernehmen und merken.
    fn programm_aendern(&mut self, p: Programm) {
        self.programm_setzen(p);
        if let Some(pfad) = &self.programm_fenster.pfad
            && let Err(e) = p.speichern(pfad)
        {
            self.datei.meldung = Some(format!("Einstellungen nicht gespeichert: {e}"));
        }
    }

    /// Antwort beim ersten Start: im ersten gewählten Modul beginnen.
    fn frage_beantwortet(&mut self, p: Programm) {
        self.programm_fenster.frage = None;
        self.programm_aendern(p);
        if let Some(m) = Modul::ALLE.into_iter().find(|m| m.an(&p.module)) {
            self.modul = m;
        }
    }

    /// Frage beim ersten Start (über allem anderen).
    pub(crate) fn start_frage(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.programm_fenster.frage else {
            return;
        };
        let mut fertig = None;
        egui::Modal::new(egui::Id::new("start_frage")).show(ctx, |ui| {
            ui.heading("Willkommen bei JojoTechLab CAD");
            ui.label("Zwei kurze Fragen, damit du nur siehst, was du brauchst.");
            ui.add_space(10.0);
            auswahl(ui, &mut p, false);
            ui.weak("Du kannst das jederzeit unter „Einstellungen“ ändern.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(p.module.eins_an(), egui::Button::new("Los geht's"))
                    .on_disabled_hover_text("Bitte oben mindestens ein Modul ankreuzen.")
                    .clicked()
                {
                    fertig = Some(p);
                }
                if ui.button("Überspringen (alles zeigen)").clicked() {
                    fertig = Some(Programm::default());
                }
            });
        });
        self.programm_fenster.frage = Some(p);
        if let Some(p) = fertig {
            self.frage_beantwortet(p);
        }
    }

    /// Helles oder dunkles Fenster anwenden.
    pub(crate) fn thema_anwenden(&self, ctx: &egui::Context) {
        let wahl = match self.programm.aussehen.thema {
            Thema::System => egui::ThemePreference::System,
            Thema::Hell => egui::ThemePreference::Light,
            Thema::Dunkel => egui::ThemePreference::Dark,
        };
        if ctx.options(|o| o.theme_preference) != wahl {
            ctx.set_theme(wahl);
        }
    }

    /// Fenster "Einstellungen": wirkt sofort.
    pub(crate) fn einstellungen_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.programm_fenster.offen;
        let mut p = self.programm;
        egui::Window::new("Einstellungen")
            .open(&mut offen)
            .resizable(false)
            // Nicht über den Leisten: man soll die Wirkung sofort sehen
            .default_pos([440.0, 130.0])
            .show(ctx, |ui| {
                auswahl(ui, &mut p, true);
                farben(ui, &mut p.aussehen);
                ui.weak("Wirkt sofort. Es wird nur ausgeblendet, dein Plan bleibt gleich.");
                ui.weak("Warnungen (z. B. Kurzschluss) siehst du in jeder Stufe.");
            });
        self.programm_fenster.offen = offen;
        if p != self.programm {
            self.programm_aendern(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erster_start_fragt_und_merkt_sich_die_antwort() {
        let ordner = std::env::temp_dir().join(format!("ecad-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let pfad = ordner.join("einstellungen.json");

        let mut app = ElektroCadApp::neu();
        app.programm_laden_von(Some(pfad.clone()));
        assert!(app.programm_fenster.frage.is_some(), "erster Start fragt");
        let mut wahl = START_WAHL;
        wahl.module.platine = true;
        app.frage_beantwortet(wahl);
        assert!(app.programm_fenster.frage.is_none());
        assert_eq!(app.modul, Modul::Platine);

        // Zweiter Start: keine Frage, gleiche Einstellung
        let mut app = ElektroCadApp::neu();
        app.programm_laden_von(Some(pfad.clone()));
        assert!(app.programm_fenster.frage.is_none());
        assert_eq!(app.programm, wahl);

        // Kaputte Datei: Meldung und neue Frage
        std::fs::write(&pfad, "kaputt").unwrap();
        let mut app = ElektroCadApp::neu();
        app.programm_laden_von(Some(pfad));
        assert!(app.programm_fenster.frage.is_some());
        assert!(app.datei.meldung.is_some());
        std::fs::remove_dir_all(&ordner).unwrap();
    }
}
