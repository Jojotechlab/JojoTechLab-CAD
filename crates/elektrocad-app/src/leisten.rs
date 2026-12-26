//! Projektbaum, Statuszeile und Hauptschleife.

use super::*;
use crate::zeilen::finger;

impl ElektroCadApp {
    pub(crate) fn projektbaum(&mut self, ui: &mut egui::Ui) {
        ui.heading("📁 Projekt");
        ui.label(&self.projekt.name);
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Blätter");
            if ui.button("+ Neues Blatt").clicked() {
                self.neues_blatt();
            }
        });
        let mut wechsel = None;
        for (i, blatt) in self.projekt.blaetter.iter().enumerate() {
            let aktiv = blatt.id == self.blatt;
            let titel = format!("{}  {}", i + 1, blatt.name);
            if ui.selectable_label(aktiv, titel).clicked() {
                wechsel = Some(blatt.id);
            }
            if aktiv {
                ui.indent(blatt.id.0, |ui| {
                    let teile = &blatt.bauteile;
                    self.zeilen[1].zeigen(
                        ui,
                        teile.len(),
                        |i| finger((&teile[i].kennzeichen, &teile[i].symbol)),
                        |ui, i| {
                            ui.label(format!("{}  ({})", teile[i].kennzeichen, teile[i].symbol))
                        },
                    );
                    ui.weak(format!(
                        "{} Leitungen, {} Schienen",
                        blatt.leitungen.len(),
                        blatt.schienen.len()
                    ));
                });
            }
        }
        if let Some(id) = wechsel {
            self.blatt_wechseln(id);
        }
        ui.separator();
        ui.weak("Bild auf / Bild ab: Blatt wechseln");
    }

    /// Neues Blatt am Ende anlegen und zeigen.
    pub(crate) fn neues_blatt(&mut self) {
        self.verlauf.merken(&self.projekt);
        let nr = self.projekt.blaetter.len() + 1;
        // Gleiches Papier und Formblatt wie das gezeigte Blatt
        let vorbild = self
            .projekt
            .blatt(self.blatt)
            .map(|b| (b.vorlage, b.formblatt.clone()));
        let id = self.projekt.blatt_anlegen(format!("Blatt {nr}"));
        if let (Some(neu), Some((vorlage, formblatt))) = (self.projekt.blaetter.last_mut(), vorbild)
        {
            neu.vorlage = vorlage;
            neu.formblatt = formblatt;
        }
        self.geaendert = true;
        self.blatt_wechseln(id);
    }

    /// Klemmenleisten (kurz): Nummer, wo, was ist angeschlossen.
    pub(crate) fn klemmen_baum(&mut self, ui: &mut egui::Ui) {
        ui.heading("🔌 Klemmenleisten");
        if self.klemmen.is_empty() {
            ui.weak("Noch keine Klemmen im Projekt.");
        }
        {
            let mut ziel: Option<usize> = None;
            let leer = |t: &str| {
                if t.is_empty() {
                    "–".to_string()
                } else {
                    t.to_string()
                }
            };
            let leisten: Vec<_> = self.klemmen.iter().collect();
            let zeigen = |ui: &mut egui::Ui, nr: usize| {
                let (leiste, klemmen) = leisten[nr];
                let r = egui::CollapsingHeader::new(leiste)
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::Grid::new(("klemmen", leiste)).show(ui, |ui| {
                            for k in klemmen {
                                ui.monospace(&k.nummer);
                                if ui.link(&k.verweis).on_hover_text("Zum Blatt").clicked() {
                                    ziel = k.verweis.split('.').next().and_then(|n| n.parse().ok());
                                }
                                ui.weak(format!("{} | {}", leer(&k.ziel_1), leer(&k.ziel_2)));
                                ui.end_row();
                            }
                        });
                    });
                match &r.body_response {
                    Some(inhalt) => r.header_response.union(inhalt.clone()),
                    None => r.header_response,
                }
            };
            self.zeilen[2].zeigen(
                ui,
                leisten.len(),
                |i| finger((leisten[i].0, leisten[i].1.len())),
                zeigen,
            );
            if let Some(id) = ziel
                .and_then(|n| self.projekt.blaetter.get(n.wrapping_sub(1)))
                .map(|b| b.id)
            {
                self.blatt_wechseln(id);
            }
        }
    }

    pub(crate) fn statuszeile(&mut self, ui: &mut egui::Ui) {
        // Bricht bei schmalem Fenster um, statt sich zu überdecken
        ui.horizontal_wrapped(|ui| {
            if let Some(m) = &self.datei.meldung {
                ui.label(m);
                ui.separator();
            }
            match self.maus_welt {
                Some(p) => ui.label(
                    format!("X {:8.2} mm   Y {:8.2} mm", p.x.als_mm(), p.y.als_mm())
                        .replace('.', ","),
                ),
                None => ui.label("X –   Y –"),
            };
            ui.separator();
            // Adresse unter der Maus, z. B. "1.B3" (Blatt.ZeileSpalte)
            let feld = self
                .maus_welt
                .and_then(|p| self.projekt.format_von(self.blatt).feld_bei(p));
            let nummer = self.projekt.blatt_nummer(self.blatt).unwrap_or(1);
            match feld {
                Some(f) => ui.label(format!("Feld {}", seitenverweis(nummer, f))),
                None => ui.label("Feld –"),
            };
            ui.separator();
            ui.label(format!("Zoom {:.0} %", self.ansicht.massstab / 4.0 * 100.0));
            ui.separator();
            let raster = if self.fb.an {
                self.fb.fang.0
            } else {
                self.raster()
            };
            ui.label(format!(
                "Raster {} mm",
                raster.als_mm().to_string().replace('.', ",")
            ));
            ui.separator();
            let (werkzeug, fb_tipp) = if self.fb.an {
                self.fb.werkzeug.text()
            } else {
                (self.werkzeug, "")
            };
            ui.label(format!("Werkzeug: {werkzeug}"));
            let gegenstueck = self.gegenstueck_wartet().map(|t| {
                let geraet = ecad_core::geraet_von(&t.kennzeichen);
                format!("Klicken = {geraet} hier einsetzen, Esc = aufhören")
            });
            let tipp = match self.werkzeug {
                _ if self.fb.an => fb_tipp,
                "Symbol" if gegenstueck.is_some() => gegenstueck.as_deref().unwrap_or_default(),
                "Auswahl" => {
                    "Klicken = markieren, ziehen = verschieben, R = drehen, Entf = löschen, F1 = Tasten"
                }
                "Symbol" => "Klicken = Symbol setzen",
                "Text" => "Klicken = Text setzen, dann rechts schreiben",
                "Einfügen" => "Klicken = hier absetzen, Esc = abbrechen",
                "Leitung" => "Klicken = Punkt, Doppelklick/Enter = fertig, Esc = abbrechen",
                "Raum" => "Erste Ecke klicken, dann gegenüberliegende Ecke. Esc = abbrechen",
                _ => "",
            };
            ui.weak(tipp);
            ui.separator();
            self.mcp_schalter(ui);
            ui.separator();
            ui.weak("Hilfsmittel: Pläne prüft immer eine Elektrofachkraft.");
        });
    }
}

impl eframe::App for ElektroCadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Bild auf / Bild ab: vorheriges / nächstes Blatt
        let schritt = ctx.input(|i| {
            if i.key_pressed(egui::Key::PageDown) {
                1
            } else if i.key_pressed(egui::Key::PageUp) {
                -1
            } else {
                0
            }
        });
        if schritt != 0
            && let Some(id) = self.projekt.nachbar_blatt(self.blatt, schritt)
        {
            self.blatt_wechseln(id);
        }
        self.thema_anwenden(ctx);
        self.extra_tasten(ctx);
        self.tasten_bearbeiten(ctx);
        self.import_fenster(ctx);
        self.bauteile_fenster(ctx);
        self.katalog_fenster(ctx);
        self.stromkreise_fenster(ctx);
        self.stueckliste_fenster(ctx);
        self.bmk_fenster(ctx);
        self.klemmen_fenster(ctx);
        self.kabel_fenster(ctx);
        self.leitungen_fenster(ctx);
        self.querverweise_fenster(ctx);
        self.aufbau_fenster(ctx);
        self.pruefen_fenster(ctx);
        self.symbol_editor_fenster(ctx);
        self.footprint_fenster(ctx);
        self.platine_fenster(ctx);
        self.einstellungen_fenster(ctx);
        self.hilfe_fenster(ctx);
        self.suchen_fenster(ctx);
        self.vergleich_fenster(ctx);
        self.makro_fenster(ctx);
        self.simulation_fenster(ctx);
        self.sps_fenster(ctx);
        self.etiketten_fenster(ctx);
        self.verknuepfung_fenster(ctx);
        self.ausgabe_fenster(ctx);
        self.sicherung_frage(ctx);
        self.fb_dialog(ctx);
        self.start_frage(ctx);
        // Erst neu berechnen: Speichern, Schließen und Live-Neuladen
        // müssen wissen, ob es ungespeicherte Änderungen gibt
        if self.geaendert {
            self.neu_berechnen();
        }
        self.sichern_pruefen(ctx);
        self.datei_tasten(ctx);
        self.schliessen_pruefen(ctx);
        self.datei_frage(ctx);
        self.konflikt_frage(ctx);
        self.live_pruefen(ctx);
        // Titel nur bei Änderung senden
        let titel = self.titel();
        if titel != self.titel_alt {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(titel.clone()));
            self.titel_alt = titel;
        }
        egui::TopBottomPanel::top("reiter").show(ctx, |ui| self.reiter_und_werkzeuge(ui));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| self.statuszeile(ui));
        egui::TopBottomPanel::bottom("meldungen")
            .resizable(true)
            .show(ctx, |ui| self.meldungen(ui));
        egui::SidePanel::right("eigenschaften")
            .resizable(true)
            .default_width(300.0)
            .show_animated(ctx, self.eigenschaften_offen, |ui| self.eigenschaften(ui));
        egui::SidePanel::left("icons")
            .resizable(false)
            .exact_width(46.0)
            .show(ctx, |ui| self.icon_spalte(ui));
        egui::SidePanel::left("bereich")
            .resizable(true)
            .default_width(240.0)
            .show_animated(ctx, self.bereich.is_some(), |ui| self.bereich_inhalt(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.zeichenflaeche(ui));
    }
}
