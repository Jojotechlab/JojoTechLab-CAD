//! Eigenschaften-Leiste rechts und Potenziale (ausgelagert aus main.rs, unverändert).

use super::*;
use crate::einstellungen::Einstellungen;

impl ElektroCadApp {
    /// Eigenschaften-Leiste rechts: markiertes Objekt, Stromkreise, Querverweise.
    pub(crate) fn eigenschaften(&mut self, ui: &mut egui::Ui) {
        if self.fb.an {
            egui::ScrollArea::vertical().show(ui, |ui| self.fb_eigenschaften(ui));
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            // --- Markiertes Objekt ---
            self.auswahl_bearbeiten(ui);
            // --- Stromkreise (Haus) ---
            if self.zeigt(Funktion::Stromkreise)
                && (self.modul == Modul::Haus || !self.projekt.stromkreise.is_empty())
            {
                self.stromkreise_kurz(ui);
            }
            if self.zeigt(Funktion::Querverweise) {
                self.querverweise_bearbeiten(ui);
            }
            if self.auswahl.is_none() {
                ui.separator();
                ui.weak("Blatt, Schienen, Vorlage und Schriftfeld: links unter 📄 Blatt.");
            }
        });
    }

    /// Einstellungen des Blatts (linke Leiste, Bereich "Blatt"):
    /// Name, Potenzialschienen, Vorlage (Papier, Spalten, Zeilen, Gitter), Schriftfeld, Variablen.
    pub(crate) fn blatt_einstellungen(&mut self, ui: &mut egui::Ui) {
        let vorher = Einstellungen::von(&self.projekt, self.blatt);
        self.blatt_felder(ui);
        // Alles hier zählt als Änderung (Stern im Titel, Rückgängig)
        self.einstellungen_pruefen(ui.ctx(), vorher);
    }

    fn blatt_felder(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // --- Blatt ---
            ui.heading("📄 Blatt");
            let nummer = self.projekt.blatt_nummer(self.blatt).unwrap_or(1);
            if let Some(blatt) = self
                .projekt
                .blaetter
                .iter_mut()
                .find(|b| b.id == self.blatt)
            {
                egui::Grid::new("blatt").num_columns(2).show(ui, |ui| {
                    ui.label("Nummer");
                    ui.label(nummer.to_string());
                    ui.end_row();
                    ui.label("Name");
                    ui.text_edit_singleline(&mut blatt.name);
                    ui.end_row();
                    ui.label("Beschreibung");
                    ui.text_edit_multiline(&mut blatt.beschreibung);
                    ui.end_row();
                    // Maßstab für Grundrisse (Raumflächen)
                    ui.label("Maßstab");
                    ui.horizontal(|ui| {
                        let mut n = blatt.massstab.unwrap_or(1);
                        ui.label("1 :");
                        if ui
                            .add(egui::DragValue::new(&mut n).range(1..=1000))
                            .changed()
                        {
                            blatt.massstab = (n > 1).then_some(n);
                        }
                    });
                    ui.end_row();
                });
            }

            self.potenziale_bearbeiten(ui);

            // --- Vorlage ---
            ui.separator();
            ui.heading("Vorlage");
            let alt = self.projekt.format_von(self.blatt);
            let eigene = self.projekt.hat_eigene_vorlage(self.blatt);
            let mut fuer_alle = !eigene;
            ui.horizontal(|ui| {
                ui.label("Gilt für");
                ui.selectable_value(&mut fuer_alle, true, "alle Blätter");
                ui.selectable_value(&mut fuer_alle, false, "nur dieses Blatt");
            });
            let mut neu = None;
            // Formblatt der gewählten Vorlage (innen `None` = automatischer Rahmen)
            let mut formblatt = None;
            egui::CollapsingHeader::new("Vorlage auswählen")
                .default_open(false)
                .show(ui, |ui| {
                    for v in ecad_core::Vorlage::mitgeliefert() {
                        if ui.selectable_label(false, v.name).clicked() {
                            neu = v.format().ok();
                            formblatt = Some(None);
                        }
                    }
                    if !self.vorlagen.is_empty() {
                        ui.separator();
                        ui.weak("Eigene Vorlagen:");
                        for (v, _) in &self.vorlagen {
                            if ui.selectable_label(false, &v.name).clicked() {
                                neu = Some(v.blattformat);
                                formblatt = Some(v.formblatt.clone());
                                self.projekt.schriftfeld = v.schriftfeld.clone();
                            }
                        }
                    }
                });
            let (mut papier, mut quer, mut spalten, mut zeilen) =
                (alt.papier, alt.quer, alt.spalten, alt.zeilen);
            egui::Grid::new("format").num_columns(2).show(ui, |ui| {
                ui.label("Papier");
                egui::ComboBox::from_id_salt("papier")
                    .selected_text(papier.name())
                    .show_ui(ui, |ui| {
                        for p in ecad_core::Papier::ALLE {
                            ui.selectable_value(&mut papier, p, p.name());
                        }
                    });
                ui.end_row();
                ui.label("Lage");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut quer, true, "quer");
                    ui.selectable_value(&mut quer, false, "hoch");
                });
                ui.end_row();
                ui.label("Spalten (1, 2 …)");
                ui.add(
                    egui::DragValue::new(&mut spalten).range(1..=ecad_core::rahmen::MAX_SPALTEN),
                );
                ui.end_row();
                ui.label("Zeilen (A, B …)");
                ui.add(egui::DragValue::new(&mut zeilen).range(1..=26));
                ui.end_row();
                ui.label("Gitter");
                ui.checkbox(&mut self.gitter_zeigen, "Spalten/Zeilen-Linien zeigen");
                ui.end_row();
            });
            if (papier, quer, spalten, zeilen) != (alt.papier, alt.quer, alt.spalten, alt.zeilen) {
                match ecad_core::Blattformat::neu(papier, quer, spalten, zeilen) {
                    Ok(f) => {
                        neu = Some(ecad_core::Blattformat {
                            spalte_start: alt.spalte_start,
                            zeile_start: alt.zeile_start.min(26 - zeilen),
                            ..f
                        })
                    }
                    Err(e) => self.vorlage_meldung = Some(e.to_string()),
                }
            }
            let umschalten = fuer_alle == eigene; // Auswahl "alle / nur dieses" geändert
            if umschalten || neu.is_some() {
                self.vor_vorlage = Some(self.projekt.clone());
                self.fb.leeren();
            }
            if umschalten {
                let _ = self.projekt.vorlage_umschalten(self.blatt, fuer_alle);
            }
            if let Some(f) = neu {
                let _ = self.projekt.vorlage_setzen(self.blatt, f, fuer_alle);
                if let Some(fb) = formblatt {
                    let _ = self.projekt.formblatt_setzen(self.blatt, fb, fuer_alle);
                }
                self.vorlage_meldung = None;
                self.eingepasst = false;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Formblatt zeichnen").clicked() {
                    self.fb_schalten(true);
                }
                if ui.button("Rahmen erzeugen …").clicked() {
                    self.fb_dialog_oeffnen();
                }
            });
            if self.projekt.formblatt_von(self.blatt).is_some() {
                ui.weak("Eigenes Formblatt: Rahmen und Schriftfeld gehen beim Ändern mit. Selbst Gezeichnetes danach bitte ansehen.");
            }
            let f = self.projekt.format_von(self.blatt);
            ui.weak(
                format!(
                    "{} × {} mm · Spalte {} mm · Zeile {} mm",
                    f.breite.als_mm(),
                    f.hoehe.als_mm(),
                    f.spalten_breite.als_mm(),
                    f.zeilen_hoehe.als_mm()
                )
                .replace('.', ","),
            );
            let bereich = f.zeichenbereich();
            let draussen = self
                .projekt
                .blatt(self.blatt)
                .map(|b| {
                    b.bauteile
                        .iter()
                        .filter(|t| !bereich.enthaelt(t.lage.position))
                        .count()
                })
                .unwrap_or(0);
            if draussen > 0 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("Achtung: {draussen} Bauteil(e) liegen außerhalb des Rahmens."),
                );
            }

            let schienen = self.projekt.schienen_ausserhalb(self.blatt);
            if schienen > 0 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("Achtung: {schienen} Schiene(n) ragen über den Rahmen. Bitte Bauteile und Schienen verschieben."),
                );
            }

            // --- Vorlage speichern ---
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.vorlage_name)
                        .hint_text("Name der Vorlage")
                        .desired_width(130.0),
                );
                if ui.button("Speichern").clicked() {
                    self.vorlage_speichern();
                }
            });
            if let Some(m) = &self.vorlage_meldung {
                ui.weak(m);
            }

            // --- Schriftfeld ---
            ui.separator();
            ui.heading("Schriftfeld");
            let sf = &mut self.projekt.schriftfeld;
            egui::Grid::new("schriftfeld")
                .num_columns(2)
                .show(ui, |ui| {
                    let felder: [(&str, &mut String); 9] = [
                        ("Firma", &mut sf.firma),
                        ("Titel", &mut sf.titel),
                        ("Sachnummer", &mut sf.sachnummer),
                        ("Dokumentenart", &mut sf.dokumentenart),
                        ("Erstellt durch", &mut sf.erstellt_durch),
                        ("Ausgabedatum", &mut sf.ausgabedatum),
                        ("Abteilung", &mut sf.abteilung),
                        ("Genehmigt von", &mut sf.genehmigt_von),
                        ("Maßstab", &mut sf.massstab),
                    ];
                    for (name, wert) in felder {
                        ui.label(name);
                        ui.text_edit_singleline(wert);
                        ui.end_row();
                    }
                });

            // --- Variablen ---
            ui.separator();
            ui.heading("Variablen");
            egui::CollapsingHeader::new("Feste Variablen").show(ui, |ui| {
                for (name, info) in ecad_core::variablen::FESTE_VARIABLEN {
                    ui.horizontal(|ui| {
                        ui.monospace(format!("{{{name}}}"));
                        ui.weak(info);
                    });
                }
            });
            ui.label("Eigene Variablen:");
            let mut loeschen = None;
            for (name, wert) in self.projekt.variablen.iter_mut() {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{{{name}}}"));
                    ui.add(egui::TextEdit::singleline(wert).desired_width(110.0));
                    if ui
                        .small_button("x")
                        .on_hover_text("Variable löschen")
                        .clicked()
                    {
                        loeschen = Some(name.clone());
                    }
                });
            }
            if let Some(n) = loeschen {
                self.projekt.variablen.remove(&n);
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.neue_variable)
                        .hint_text("neuer Name")
                        .desired_width(110.0),
                );
                let name = self.neue_variable.trim().to_lowercase();
                let gueltig =
                    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
                if ui
                    .add_enabled(gueltig, egui::Button::new("+ Variable"))
                    .clicked()
                {
                    self.projekt.variablen.entry(name).or_default();
                    self.neue_variable.clear();
                }
            });
            ui.weak("Im Text so verwenden: Blatt {blatt} von {blaetter}");
        });
    }

    /// Potenzialschienen dieses Blatts und Potenziale des Projekts.
    fn potenziale_bearbeiten(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Potenzialschienen");
        let blatt = self.blatt;
        let namen: Vec<String> = self
            .projekt
            .potenziale
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let farben: BTreeMap<String, Color32> = namen
            .iter()
            .map(|n| (n.clone(), self.potenzial_farbe(n)))
            .collect();

        // Vorhandene Schienen: Höhe ändern oder löschen
        let mut loeschen = None;
        if let Some(b) = self.projekt.blaetter.iter_mut().find(|b| b.id == blatt) {
            if b.schienen.is_empty() {
                ui.weak("Noch keine Schienen auf diesem Blatt.");
            }
            let verweise = &self.verweise;
            egui::Grid::new("schienen").num_columns(5).show(ui, |ui| {
                if !b.schienen.is_empty() {
                    ui.weak("Potenzial");
                    ui.weak("Höhe");
                    ui.weak("woher");
                    ui.weak("wohin");
                    ui.end_row();
                }
                for s in &mut b.schienen {
                    let farbe = farben.get(&s.potenzial).copied().unwrap_or(Color32::GRAY);
                    ui.horizontal(|ui| {
                        farbfeld(ui, farbe);
                        ui.strong(&s.potenzial);
                    });
                    let mut y = s.y.als_mm();
                    let feld = egui::DragValue::new(&mut y)
                        .speed(0.5)
                        .suffix(" mm")
                        .fixed_decimals(1);
                    if ui.add(feld).on_hover_text("Höhe (Y) der Schiene").changed() {
                        // auf das 2,5-mm-Raster fangen
                        s.y = Laenge::mm_f(y).auf_raster(RASTER);
                    }
                    // Seitenverweise: leer = automatisch (grau als Hinweis), "-" = aus
                    let v = verweise.iter().find(|v| v.schiene == s.id);
                    let auto_l = v.and_then(|v| v.links_auto.clone()).unwrap_or_default();
                    let auto_r = v.and_then(|v| v.rechts_auto.clone()).unwrap_or_default();
                    for (wert, auto) in [
                        (&mut s.verweis_links, auto_l),
                        (&mut s.verweis_rechts, auto_r),
                    ] {
                        let mut text = wert.clone().unwrap_or_default();
                        let feld = egui::TextEdit::singleline(&mut text)
                            .hint_text(if auto.is_empty() { "–".into() } else { auto })
                            .desired_width(50.0);
                        if ui
                            .add(feld)
                            .on_hover_text(
                                "Seitenverweis. Leer = automatisch, \"-\" = ausblenden, \
                                 sonst eigener Text.",
                            )
                            .changed()
                        {
                            *wert = (!text.trim().is_empty()).then_some(text);
                        }
                    }
                    if ui
                        .small_button("x")
                        .on_hover_text("Schiene löschen")
                        .clicked()
                    {
                        loeschen = Some(s.id);
                    }
                    ui.end_row();
                }
            });
        }
        if let Some(id) = loeschen {
            let _ = self.projekt.schiene_loeschen(blatt, id);
        }

        // Neue Schiene
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("neue_schiene")
                .width(70.0)
                .selected_text(&self.neue_schiene)
                .show_ui(ui, |ui| {
                    for n in &namen {
                        ui.selectable_value(&mut self.neue_schiene, n.clone(), n);
                    }
                });
            ui.add(
                egui::DragValue::new(&mut self.neue_schiene_y)
                    .speed(0.5)
                    .suffix(" mm"),
            );
            if ui.button("+ Schiene").clicked() {
                let y = Laenge::mm_f(self.neue_schiene_y).auf_raster(RASTER);
                if self
                    .projekt
                    .schiene_setzen(blatt, &self.neue_schiene, y)
                    .is_ok()
                {
                    self.neue_schiene_y += SCHIENEN_ABSTAND.als_mm();
                }
            }
        });
        egui::ComboBox::from_id_salt("satz")
            .selected_text("Satz einfügen …")
            .show_ui(ui, |ui| {
                for satz in SchienenSatz::ALLE {
                    if ui.selectable_label(false, satz.name()).clicked() {
                        let _ = self.projekt.schienen_satz_standard(blatt, satz);
                    }
                }
            });

        // Potenziale des Projekts (gelten auf allen Blättern)
        egui::CollapsingHeader::new("Potenziale im Projekt").show(ui, |ui| {
            egui::Grid::new("potenziale").num_columns(3).show(ui, |ui| {
                for p in &mut self.projekt.potenziale {
                    let mut rgb = [p.farbe.0, p.farbe.1, p.farbe.2];
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        p.farbe = Farbe(rgb[0], rgb[1], rgb[2]);
                    }
                    ui.strong(&p.name);
                    egui::ComboBox::from_id_salt(("art", p.name.clone()))
                        .selected_text(p.art.name())
                        .show_ui(ui, |ui| {
                            for art in Art::ALLE {
                                ui.selectable_value(&mut p.art, art, art.name());
                            }
                        });
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.neues_potenzial)
                        .hint_text("z. B. 230V")
                        .desired_width(90.0),
                );
                let name = self.neues_potenzial.trim().to_string();
                let frei = !name.is_empty() && self.projekt.potenzial(&name).is_none();
                if ui
                    .add_enabled(frei, egui::Button::new("+ Potenzial"))
                    .clicked()
                {
                    let neu = Potenzial::neu(name, Art::Sonstiges, Farbe(90, 90, 90));
                    let _ = self.projekt.potenzial_anlegen(neu);
                    self.neues_potenzial.clear();
                }
            });
            ui.weak("Gleicher Name = verbunden, auch auf anderen Blättern.");
        });
    }
}
