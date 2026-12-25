//! Menü "Formblatt", Werkzeugzeile der Ebene, Vorlagen-Dateien.

use ecad_core::formblatt::Formblatt;

use super::formblatt_ebene::{Fang, FbWerkzeug};
use super::*;

/// Was im Menü gewählt wurde.
#[derive(Clone, Copy)]
enum Aktion {
    Bearbeiten,
    Erzeugen,
    Laden,
    Speichern,
    /// Leeres Formblatt; `true` = alle Blätter
    Entfernen(bool),
    /// Zurück zum automatischen Rahmen; `true` = alle Blätter
    Standard(bool),
}

impl ElektroCadApp {
    /// Menü "Formblatt" im Kopf.
    pub(crate) fn formblatt_menue(&mut self, ui: &mut egui::Ui) {
        let mut wahl = None;
        ui.menu_button("Formblatt", |ui| {
            let mut punkt = |ui: &mut egui::Ui, text: &str, tipp: &str, a: Aktion| {
                if ui.button(text).on_hover_text(tipp).clicked() {
                    wahl = Some(a);
                    ui.close();
                }
            };
            let text = if self.fb.an {
                "✔ Formblatt-Ebene bearbeiten"
            } else {
                "Formblatt-Ebene bearbeiten"
            };
            punkt(
                ui,
                text,
                "Rahmen, Schriftfeld und Logo frei zeichnen. Der Plan ist solange verborgen.",
                Aktion::Bearbeiten,
            );
            ui.separator();
            punkt(
                ui,
                "Automatisch erzeugen …",
                "Rahmen aus Maßen, Spalten und Zeilen",
                Aktion::Erzeugen,
            );
            punkt(ui, "Laden …", "Vorlagen-Datei laden", Aktion::Laden);
            punkt(
                ui,
                "Speichern …",
                "Papier, Formblatt und Schriftfeld als Vorlagen-Datei",
                Aktion::Speichern,
            );
            ui.separator();
            ui.menu_button("Entfernen", |ui| {
                punkt(ui, "Dieses Blatt", "", Aktion::Entfernen(false));
                punkt(ui, "Alle Blätter", "", Aktion::Entfernen(true));
            });
            ui.menu_button("Standard-Rahmen wiederherstellen", |ui| {
                punkt(ui, "Dieses Blatt", "", Aktion::Standard(false));
                punkt(ui, "Alle Blätter", "", Aktion::Standard(true));
            });
        });
        match wahl {
            Some(Aktion::Bearbeiten) => self.fb_schalten(!self.fb.an),
            Some(Aktion::Erzeugen) => self.fb_dialog_oeffnen(),
            Some(Aktion::Laden) => self.formblatt_laden(),
            Some(Aktion::Speichern) => self.formblatt_speichern(),
            Some(Aktion::Entfernen(alle)) => {
                self.formblatt_ersetzen(Some(Formblatt::default()), alle)
            }
            Some(Aktion::Standard(alle)) => self.formblatt_ersetzen(None, alle),
            None => {}
        }
    }

    /// Ganzes Formblatt austauschen. `None` = automatischer Rahmen.
    pub(crate) fn formblatt_ersetzen(&mut self, neu: Option<Formblatt>, alle: bool) {
        let vorher = self.projekt.clone();
        let schon_standard = neu.is_none() && self.projekt.formblatt_von(self.blatt).is_none();
        if alle || !schon_standard {
            let _ = self.projekt.formblatt_setzen(self.blatt, neu, alle);
        }
        self.formblatt_getauscht(&vorher);
    }

    /// Nach dem Austauschen: Auswahl weg, ein Rückgängig-Schritt.
    pub(crate) fn formblatt_getauscht(&mut self, vorher: &Projekt) {
        self.fb.leeren();
        if *vorher != self.projekt {
            self.verlauf.merken(vorher);
            self.geaendert = true;
        }
    }

    /// Zeile 2 im Kopf, solange die Ebene an ist.
    pub(crate) fn fb_werkzeugzeile(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(" Formblatt-Ebene ")
                .strong()
                .color(Color32::WHITE)
                .background_color(Color32::from_rgb(30, 90, 190)),
        )
        .on_hover_text("Der Plan ist verborgen, bis du auf „Fertig“ klickst.");
        for w in FbWerkzeug::ALLE {
            let (name, tipp) = w.text();
            let knopf = ui.selectable_label(self.fb.werkzeug == w, name);
            if knopf.on_hover_text(tipp).clicked() {
                self.fb_zug_abbrechen();
                self.fb.punkte.clear();
                self.fb.bild_wahl = None;
                self.fb.werkzeug = w;
                if w == FbWerkzeug::Bild {
                    self.fb_bild_waehlen();
                }
            }
        }
        ui.separator();
        ui.label("Fang");
        egui::ComboBox::from_id_salt("fb_fang")
            .width(70.0)
            .selected_text(self.fb.fang.name())
            .show_ui(ui, |ui| {
                for f in Fang::ALLE {
                    ui.selectable_value(&mut self.fb.fang, f, f.name());
                }
            });
        ui.separator();
        ui.label("Gilt für");
        let alle = !self.projekt.hat_eigene_vorlage(self.blatt);
        let mut neu = alle;
        ui.selectable_value(&mut neu, true, "alle Blätter");
        ui.selectable_value(&mut neu, false, "nur dieses Blatt");
        if neu != alle {
            let vorher = self.projekt.clone();
            let _ = self.projekt.vorlage_umschalten(self.blatt, neu);
            self.formblatt_getauscht(&vorher);
        }
        ui.separator();
        if ui
            .button("✔ Fertig")
            .on_hover_text("Zurück zum Plan")
            .clicked()
        {
            self.fb_schalten(false);
        }
    }

    /// Bilddatei wählen; der nächste Klick setzt das Bild.
    fn fb_bild_waehlen(&mut self) {
        let Some(pfad) = pfad_oder("ELEKTROCAD_BILD", || {
            rfd::FileDialog::new()
                .add_filter("Bild", &["png", "jpg", "jpeg"])
                .set_title("Bild oder Logo wählen")
                .pick_file()
        }) else {
            self.fb.werkzeug = FbWerkzeug::Auswahl;
            return;
        };
        let bild = std::fs::read(&pfad)
            .map_err(|e| format!("Datei nicht lesbar: {e}"))
            .and_then(|d| ecad_io::bild::aus_datei(&d));
        match bild {
            Ok(b) => {
                let name = pfad.file_stem().unwrap_or_default().to_string_lossy();
                self.fb.bild_wahl = Some((name.into_owned(), b));
            }
            Err(e) => {
                self.fb.werkzeug = FbWerkzeug::Auswahl;
                self.datei.meldung = Some(e);
            }
        }
    }

    /// Papier, Formblatt und Schriftfeld-Texte des Blatts als Vorlage.
    pub(crate) fn als_vorlage(&self, name: String) -> vorlage::VorlagenDatei {
        vorlage::VorlagenDatei {
            name,
            blattformat: self.projekt.format_von(self.blatt),
            schriftfeld: self.projekt.schriftfeld.clone(),
            formblatt: self.projekt.formblatt_von(self.blatt).cloned(),
        }
    }

    fn formblatt_speichern(&mut self) {
        let ordner = vorlage::vorlagen_ordner();
        let Some(mut pfad) = pfad_oder("ELEKTROCAD_FORMBLATT", || {
            let mut d = dialog("Formblatt speichern")
                .set_file_name(format!("Formblatt.{}", vorlage::VORLAGE_ENDUNG));
            // Im Vorlagen-Ordner taucht die Datei gleich unter "Eigene Vorlagen" auf
            if let Some(o) = &ordner {
                let _ = std::fs::create_dir_all(o);
                d = d.set_directory(o);
            }
            d.save_file()
        }) else {
            return;
        };
        if pfad
            .extension()
            .is_none_or(|e| e != vorlage::VORLAGE_ENDUNG)
        {
            pfad.as_mut_os_string()
                .push(format!(".{}", vorlage::VORLAGE_ENDUNG));
        }
        let name = pfad.file_stem().unwrap_or_default().to_string_lossy();
        let text = self.als_vorlage(name.into_owned()).als_text();
        self.datei.meldung = Some(match std::fs::write(&pfad, text) {
            Ok(()) => format!("Formblatt gespeichert: {}", pfad.display()),
            Err(e) => format!("Formblatt nicht gespeichert: {e}"),
        });
        if let Some(o) = ordner {
            self.vorlagen = vorlage::vorlagen_auflisten(&o);
        }
    }

    fn formblatt_laden(&mut self) {
        let Some(pfad) = pfad_oder("ELEKTROCAD_FORMBLATT", || {
            let mut d = dialog("Formblatt laden");
            if let Some(o) = vorlage::vorlagen_ordner().filter(|o| o.is_dir()) {
                d = d.set_directory(o);
            }
            d.pick_file()
        }) else {
            return;
        };
        self.datei.meldung = Some(match vorlage::VorlagenDatei::laden(&pfad) {
            Ok(v) => {
                let text = format!("Formblatt geladen: {}", v.name);
                self.vorlage_anwenden(v);
                text
            }
            Err(e) => format!("Formblatt nicht geladen: {e}"),
        });
    }

    /// Vorlage auf das Blatt (oder alle Blätter) legen. Schriftfeld-Texte
    /// des Projekts bleiben, nur leere Felder werden gefüllt.
    fn vorlage_anwenden(&mut self, v: vorlage::VorlagenDatei) {
        let vorher = self.projekt.clone();
        let alle = !self.projekt.hat_eigene_vorlage(self.blatt);
        let _ = self.projekt.vorlage_setzen(self.blatt, v.blattformat, alle);
        let _ = self.projekt.formblatt_setzen(self.blatt, v.formblatt, alle);
        let (sf, neu) = (&mut self.projekt.schriftfeld, v.schriftfeld);
        for (alt, neu) in [
            (&mut sf.firma, neu.firma),
            (&mut sf.titel, neu.titel),
            (&mut sf.sachnummer, neu.sachnummer),
            (&mut sf.dokumentenart, neu.dokumentenart),
            (&mut sf.erstellt_durch, neu.erstellt_durch),
            (&mut sf.ausgabedatum, neu.ausgabedatum),
            (&mut sf.abteilung, neu.abteilung),
            (&mut sf.genehmigt_von, neu.genehmigt_von),
            (&mut sf.massstab, neu.massstab),
        ] {
            if alt.trim().is_empty() {
                *alt = neu;
            }
        }
        self.eingepasst = false;
        self.formblatt_getauscht(&vorher);
    }
}

/// Dateiauswahl; für Tests und Screenshots kommt der Pfad aus der Umgebung.
fn pfad_oder(
    env: &str,
    dialog: impl FnOnce() -> Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    match std::env::var_os(env).filter(|p| !p.is_empty()) {
        Some(p) => Some(p.into()),
        None => dialog(),
    }
}

fn dialog(titel: &str) -> rfd::FileDialog {
    rfd::FileDialog::new()
        .add_filter("JojoTechLab-CAD-Vorlage", &[vorlage::VORLAGE_ENDUNG])
        .set_title(titel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Blattformat, Papier};

    #[test]
    fn dialog_startet_mit_dem_rahmen_vom_blatt() {
        let mut app = ElektroCadApp::neu();
        let alt = app.projekt.format_von(app.blatt);
        app.fb_dialog_oeffnen();
        let mut d = app.fb.dialog.take().unwrap();
        assert_eq!(d.format().unwrap(), alt);
        d.papier_waehlen(Papier::A4, true);
        assert_eq!(d.format().unwrap(), a4());
        d.papier_waehlen(alt.papier, alt.quer);
        assert_eq!(d.format().unwrap(), alt);
        d.spalte_start = 13;
        d.breite = 5000.0;
        assert!(d.format().is_err());
        d.breite = 250.0;
        let neu = d.format().unwrap();
        app.formblatt_erzeugen(neu, d.beschriftung, false);
        assert_eq!(app.projekt.format_von(app.blatt).spalte_start, 13);
        assert!(app.projekt.formblatt.is_none(), "nur dieses Blatt");
        app.rueckgaengig(false);
        assert_eq!(app.projekt.format_von(app.blatt), alt);
    }

    #[test]
    fn vorlage_mit_formblatt_ueberschreibt_keine_texte() {
        let mut app = ElektroCadApp::neu();
        app.projekt.schriftfeld.firma = "Neu".into();
        app.projekt.schriftfeld.abteilung.clear();
        app.formblatt_ersetzen(Some(Formblatt::default()), true);
        let mut v = app.als_vorlage("Test".into());
        v.schriftfeld.firma = "Alt".into();
        v.schriftfeld.abteilung = "Werk 2".into();
        app.formblatt_ersetzen(None, true);
        assert!(app.projekt.formblatt.is_none());
        app.vorlage_anwenden(v);
        assert_eq!(app.projekt.formblatt, Some(Formblatt::default()));
        let sf = &app.projekt.schriftfeld;
        assert_eq!(
            (sf.firma.as_str(), sf.abteilung.as_str()),
            ("Neu", "Werk 2")
        );
    }

    #[test]
    fn alle_schriftfeld_variablen_stehen_in_der_liste() {
        let namen = ecad_core::variablen::FESTE_VARIABLEN.map(|(n, _)| n);
        for z in Schriftfeld::zellen(&Blattformat::a4_quer()) {
            let inhalt = z.inhalt;
            assert!(namen.contains(&inhalt.variable()), "{inhalt:?}");
        }
    }

    /// Steht das Papier `a4` in der Vorlage und passt die Zeichnung darauf?
    fn ist_a4(app: &ElektroCadApp, wo: &str) {
        let v = app.als_vorlage("Test".into());
        let v = vorlage::VorlagenDatei::aus_text(&v.als_text()).unwrap();
        assert_eq!(v.blattformat.papier, Papier::A4, "{wo}: Papier");
        let papier = v.blattformat.papier();
        for e in v.formblatt.iter().flat_map(|f| &f.elemente) {
            let (a, b) = e.form.grenzen();
            assert!(papier.enthaelt(a) && papier.enthaelt(b), "{wo}: {e:?}");
        }
    }

    fn a4() -> Blattformat {
        Blattformat::neu(Papier::A4, true, 12, 10).unwrap()
    }

    /// Projekt A3, nur das Blatt A4: zeichnen, erzeugen, speichern, laden.
    #[test]
    fn a4_blatt_im_a3_projekt_bleibt_a4() {
        let mut app = ElektroCadApp::neu();
        let blatt = app.blatt;
        app.projekt.vorlage_setzen(blatt, a4(), false).unwrap();
        ist_a4(&app, "ohne Zeichnung");
        app.fb_schalten(true);
        app.fb_text_setzen(Punkt::mm(50, 50));
        ist_a4(&app, "gezeichnet");
        app.fb_dialog_oeffnen();
        let d = app.fb.dialog.take().unwrap();
        let f = d.format().unwrap();
        app.formblatt_erzeugen(f, d.beschriftung, d.alle);
        ist_a4(&app, "erzeugt");
        let v = app.als_vorlage("Test".into());
        app.projekt = ElektroCadApp::neu().projekt;
        app.vorlage_anwenden(v);
        ist_a4(&app, "geladen");
    }

    #[test]
    fn papier_wechseln_mit_gezeichnetem_formblatt() {
        for alle in [true, false] {
            let mut app = ElektroCadApp::neu();
            app.projekt.vorlage_umschalten(app.blatt, alle).unwrap();
            app.projekt.formblatt_mut(app.blatt).unwrap();
            app.projekt.vorlage_setzen(app.blatt, a4(), alle).unwrap();
            ist_a4(&app, "nach Papierwechsel");
        }
    }

    #[test]
    fn neues_blatt_uebernimmt_a4() {
        let mut app = ElektroCadApp::neu();
        app.projekt.vorlage_setzen(app.blatt, a4(), false).unwrap();
        app.neues_blatt();
        ist_a4(&app, "neues Blatt");
    }
}
