//! Bauteil-Datenbank öffnen, Teil zum Setzen wählen, KiCad-Import.
//! Die Suche steht in `bauteil_suche.rs`.

use super::*;

impl ElektroCadApp {
    /// KiCad-Datei oder -Ordner laden und die Liste füllen.
    pub(crate) fn import_laden(&mut self) {
        let pfad = std::path::PathBuf::from(self.import_pfad.trim());
        match ecad_io::kicad_sym::datei_importieren(&pfad) {
            Ok(i) => {
                self.import_meldung = i.hinweise;
                self.import_meldung
                    .insert(0, format!("{} Symbol(e) gefunden.", i.symbole.len()));
                self.import_liste = i.symbole.into_iter().map(|s| (s, true)).collect();
            }
            Err(e) => {
                self.import_liste.clear();
                self.import_meldung = vec![format!("Fehler: {e}")];
            }
        }
    }

    /// Datenbank öffnen (beim ersten Mal). Neue Datei bekommt die Beispiele.
    /// Pfad: ELEKTROCAD_DB, sonst neben dem Vorlagen-Ordner "bauteile.db".
    pub(crate) fn db_oeffnen(&mut self) {
        if self.db.is_some() {
            return;
        }
        if self.kat.laeuft() {
            self.db_meldung = Some("Ein Katalog wird importiert, bitte kurz warten".into());
            return;
        }
        // Schon einmal geöffnet (vor einem Katalog-Import)? Dann dieselbe Datei
        let bekannt = self.db_pfad.clone();
        let pfad = bekannt
            .or_else(|| {
                std::env::var_os("ELEKTROCAD_DB")
                    .filter(|v| !v.is_empty())
                    .map(std::path::PathBuf::from)
            })
            .or_else(|| {
                vorlage::vorlagen_ordner().and_then(|o| o.parent().map(|p| p.join("bauteile.db")))
            });
        let Some(pfad) = pfad else {
            self.db_meldung = Some("Kein Ordner für die Datenbank gefunden".into());
            return;
        };
        if let Some(o) = pfad.parent() {
            let _ = std::fs::create_dir_all(o);
        }
        let neu = !pfad.exists();
        match ecad_lib::Datenbank::oeffnen(&pfad) {
            Ok(db) => {
                self.meine.meldung = meine_symbole::namen_frei_machen(&db);
                if neu {
                    let _ = db.beispiel_fuellen();
                }
                // Footprints immer aktuell halten; Platinen-Beispiele einmalig
                let bastel = modul_haus::bastel::bastelsymbole();
                if let Err(e) = modul_platine::bauteile::beispiel_fuellen(&db, &bastel) {
                    self.db_meldung = Some(format!("Footprints: {e}"));
                }
                self.db = Some(db);
                self.db_pfad = Some(pfad);
            }
            Err(e) => self.db_meldung = Some(format!("{}: {e}", pfad.display())),
        }
    }

    /// Teil aus der Datenbank zum Setzen vorbereiten: Symbol ins Projekt holen.
    pub(crate) fn db_teil_waehlen(&mut self, e: &ecad_lib::Eintrag) {
        let Some(db) = &self.db else {
            return;
        };
        if !self.projekt.symbole.contains_key(&e.symbol) {
            match db.symbol(&e.symbol) {
                Ok(Some(sym)) => {
                    let vorher = self.projekt.clone();
                    if self.projekt.symbol_hinzufuegen(sym).is_ok() {
                        self.verlauf.merken(&vorher);
                        self.geaendert = true;
                    }
                }
                _ => {
                    self.db_meldung = Some(format!("Symbol \"{}\" fehlt", e.symbol));
                    return;
                }
            }
        }
        self.symbol_wahl = e.symbol.clone();
        self.werkzeug = "Symbol";
        self.artikel_wahl = Some((
            e.symbol.clone(),
            e.kennbuchstabe.clone(),
            bauteil_suche::artikel(e),
        ));
        self.db_meldung = Some(format!(
            "\"{}\" gewählt: jetzt auf das Blatt klicken",
            e.bezeichnung
        ));
    }

    /// Fenster "KiCad-Symbole importieren".
    pub(crate) fn import_fenster(&mut self, ctx: &egui::Context) {
        // Datei ins Fenster gezogen? Dann sofort laden.
        let fallen = ctx.input(|i| i.raw.dropped_files.first().and_then(|d| d.path.clone()));
        if let Some(p) = fallen.as_ref().filter(|p| katalog_fenster::ist_katalog(p)) {
            if self.zeigt(stufen::Funktion::Kataloge) && !self.kat.laeuft() {
                self.fenster_oeffnen(stufen::Funktion::Kataloge);
                self.kat.datei_waehlen(p.clone());
            }
        } else if let Some(p) = fallen {
            self.import_offen = true;
            self.import_pfad = p.display().to_string();
            self.import_laden();
        }
        let mut offen = self.import_offen;
        let mut schliessen = false;
        egui::Window::new("KiCad-Symbole importieren")
            .open(&mut offen)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label("Datei (.kicad_sym) oder Ordner (.kicad_symdir) – Pfad eingeben oder ins Fenster ziehen:");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.import_pfad).desired_width(330.0));
                    if ui.button("Laden").clicked() {
                        self.import_laden();
                    }
                });
                for m in &self.import_meldung {
                    ui.weak(m);
                }
                if !self.import_liste.is_empty() {
                    ui.horizontal(|ui| {
                        if ui.small_button("alle").clicked() {
                            self.import_liste.iter_mut().for_each(|e| e.1 = true);
                        }
                        if ui.small_button("keine").clicked() {
                            self.import_liste.iter_mut().for_each(|e| e.1 = false);
                        }
                    });
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (s, an) in &mut self.import_liste {
                            let schon = self.projekt.symbole.contains_key(&s.name);
                            ui.horizontal(|ui| {
                                vorschau::symbol_vorschau(ui, Some(s), 40.0);
                                ui.add_enabled(!schon, egui::Checkbox::new(an, &s.name));
                                ui.weak(format!("{} Pins, Kennbuchstabe {}", s.pins.len(), s.kennbuchstabe));
                                if schon {
                                    ui.weak("(schon da)");
                                }
                            });
                        }
                    });
                    ui.separator();
                    ui.weak(
                        "Lizenz KiCad-Bibliothek: CC-BY-SA 4.0 mit Ausnahme. In eigenen Plänen frei nutzbar. \
                         Bibliothek weitergeben: Quelle nennen, gleiche Lizenz. Herkunft wird je Symbol gespeichert.",
                    );
                    if ui.button("Ausgewählte übernehmen").clicked() {
                        let vorher = self.projekt.clone();
                        let mut neu = 0;
                        for (s, an) in &self.import_liste {
                            if *an && self.projekt.symbol_hinzufuegen(s.clone()).is_ok() {
                                if neu == 0 {
                                    // Gleich zum Setzen bereit
                                    self.symbol_wahl = s.name.clone();
                                    self.werkzeug = "Symbol";
                                }
                                neu += 1;
                            }
                        }
                        if neu > 0 {
                            self.verlauf.merken(&vorher);
                            self.geaendert = true;
                        }
                        self.import_meldung = vec![format!("{neu} Symbol(e) übernommen. Werkzeug \"Symbol\" -> Liste.")];
                        self.import_liste.clear();
                        if neu > 0 {
                            schliessen = true; // Fenster zu, gleich setzen
                        }
                    }
                }
            });
        self.import_offen = offen && !schliessen;
    }
}
