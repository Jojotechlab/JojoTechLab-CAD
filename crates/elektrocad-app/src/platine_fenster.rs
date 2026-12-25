//! Fenster "Platine": Schaltplan übernehmen, Platine mit Luftlinien ansehen.
//!
//! P2: Übernahme. P3: Platzieren auf der Fläche (siehe `platine_flaeche`).
//! Leiterbahnen kommen in P4.

use eframe::egui;

use ecad_core::{Footprint, Laenge, Platine};
use modul_platine::platzieren::{alle_anordnen, drehen, index_von, seite_wechseln};
use modul_platine::{Bericht, uebernehmen};

use crate::platine_export::export_knopf;
use crate::platine_flaeche::{PlatinenFlaeche, RASTER};

/// Zustand des Fensters.
#[derive(Default)]
pub struct PlatinenFenster {
    pub offen: bool,
    /// Ergebnis der letzten Übernahme
    pub bericht: Option<Bericht>,
    /// Beim Start automatisch übernehmen (für Screenshots)
    pub auto: bool,
    /// Zeichenfläche (Ansicht, Auswahl, Raster)
    pub flaeche: PlatinenFlaeche,
    /// Letzte DRC/ERC-Prüfung
    pub drc: crate::platine_drc::DrcStand,
    /// Ergebnis "Fertigungsdaten …"
    pub export_meldung: Option<String>,
    /// Netz für eine neue Kupferfläche
    pub flaechen_netz: Option<String>,
    /// Luftlinien, Kurzschlüsse … zum jetzigen Stand
    pub rechnung: crate::platine_rechnung::PlatinenRechnung,
}

impl PlatinenFenster {
    /// ELEKTROCAD_PLATINE=1 (oder "breite,hoehe") öffnet das Fenster und übernimmt.
    pub fn neu() -> PlatinenFenster {
        let an = std::env::var("ELEKTROCAD_PLATINE").is_ok();
        PlatinenFenster {
            offen: an,
            bericht: None,
            auto: an,
            flaeche: PlatinenFlaeche::default(),
            drc: Default::default(),
            export_meldung: None,
            flaechen_netz: None,
            rechnung: Default::default(),
        }
    }
}

impl super::ElektroCadApp {
    /// Schaltplan → Platine. Footprints aus der Datenbank, sonst eingebaut.
    pub(crate) fn platine_uebernehmen(&mut self) {
        self.db_oeffnen();
        self.verlauf.merken(&self.projekt);
        if self.projekt.platine.is_none() {
            // Neue Platine: nur das aktuelle Blatt
            let mut neu = Platine {
                blaetter: vec![self.blatt],
                ..Platine::default()
            };
            // ELEKTROCAD_PLATINE="breite,hoehe" in mm (für Screenshots)
            if let Some((b, h)) = std::env::var("ELEKTROCAD_PLATINE")
                .ok()
                .and_then(|t| crate::start::zwei_zahlen(&t))
            {
                neu.umriss.1 = ecad_core::Punkt::mm_f(b, h);
            }
            self.projekt.platine = Some(neu);
        }
        let grund = modul_platine::grundfootprints();
        let db = self.db.as_ref();
        let bibliothek = |name: &str| -> Option<Footprint> {
            db.and_then(|d| d.footprint(name).ok().flatten())
                .or_else(|| grund.iter().find(|f| f.name == name).cloned())
        };
        self.platinen.bericht = Some(uebernehmen(&mut self.projekt, &bibliothek));
        self.geaendert = true;
    }

    pub(crate) fn platine_fenster(&mut self, ctx: &egui::Context) {
        // Jedes Bild neu: Maus über der Fläche? (sonst gelten die Schaltplan-Tasten)
        self.platinen.flaeche.maus_drauf = false;
        if !self.platinen.offen {
            return;
        }
        if self.platinen.auto {
            // Erst wenn das Start-Blatt gesetzt ist (erstes Bild)
            if !self.eingepasst {
                return;
            }
            self.platinen.auto = false;
            self.platine_uebernehmen();
        }
        let mut offen = self.platinen.offen;
        egui::Window::new("Platine")
            .open(&mut offen)
            .default_size([1060.0, 660.0])
            .resizable(true)
            .show(ctx, |ui| {
                self.platine_einstellungen(ui);
                self.platine_werkzeuge(ui);
                self.platine_kupfer_werkzeuge(ui);
                ui.separator();
                // Höhe der Fläche: rechte Spalte rollt, statt das Fenster zu strecken
                let mut hoehe = 400.0;
                ui.horizontal_top(|ui| {
                    match &self.projekt.platine {
                        Some(p) => {
                            self.platinen.rechnung.aktualisieren(p);
                            let r = &self.platinen.rechnung;
                            let zeile = format!(
                                "{} Bauteile, {} Netze, {} offene Verbindungen (Luftlinien)",
                                p.teile.len(),
                                r.netze.len(),
                                r.linien.len()
                            );
                            ui.vertical(|ui| {
                                let platz = ui.available_size() - egui::vec2(330.0, 34.0);
                                let groesse = platz.max(egui::vec2(400.0, 300.0));
                                hoehe = groesse.y + 34.0;
                                self.platine_flaeche(ui, groesse);
                                ui.horizontal(|ui| {
                                    ui.label(zeile);
                                    if let Some((x, y)) = self.platinen.flaeche.maus_mm {
                                        ui.weak(format!("X {x:.2} mm  Y {y:.2} mm"));
                                    }
                                });
                            });
                        }
                        None => {
                            ui.label("Noch keine Platine. Klicke auf „Aus Schaltplan übernehmen“.");
                        }
                    }
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(280.0);
                        egui::ScrollArea::vertical()
                            .id_salt("platine_rechts")
                            .max_height(hoehe)
                            .show(ui, |ui| {
                                self.platine_bericht(ui);
                                self.platine_drc_bericht(ui);
                                self.platine_kupfer_bericht(ui);
                                self.platine_flaechen_bericht(ui);
                            });
                    });
                });
            });
        self.platinen.offen = offen;
    }

    /// Obere Zeile: Blätter, Größe, Knopf "Übernehmen".
    fn platine_einstellungen(&mut self, ui: &mut egui::Ui) {
        let blaetter: Vec<(ecad_core::Id, String)> = self
            .projekt
            .blaetter
            .iter()
            .map(|b| (b.id, b.name.clone()))
            .collect();
        let aktuell = self.blatt;
        let mut jetzt = false;
        let platine = self.projekt.platine.get_or_insert_with(|| Platine {
            blaetter: vec![aktuell],
            ..Platine::default()
        });
        // `platine` nur hier ausgeliehen, danach Vergleich mit diesem Stand
        let vorher = Some((platine.blaetter.clone(), platine.umriss));
        ui.horizontal_wrapped(|ui| {
            ui.strong("Blätter:");
            for (nr, (id, name)) in blaetter.iter().enumerate() {
                let mut an = platine.blaetter.contains(id);
                let text = format!("{} {name}", nr + 1);
                if ui.checkbox(&mut an, text).changed() {
                    platine.blaetter.retain(|b| b != id);
                    if an {
                        platine.blaetter.push(*id);
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            let (a, mut b) = platine.umriss;
            let mut breite = (b.x - a.x).als_mm();
            let mut hoehe = (b.y - a.y).als_mm();
            ui.label("Platine:");
            let w = ui.add(
                egui::DragValue::new(&mut breite)
                    .range(5.0..=500.0)
                    .suffix(" mm"),
            );
            ui.label("×");
            let h = ui.add(
                egui::DragValue::new(&mut hoehe)
                    .range(5.0..=500.0)
                    .suffix(" mm"),
            );
            if w.changed() || h.changed() {
                b.x = a.x + Laenge::mm_f(breite);
                b.y = a.y + Laenge::mm_f(hoehe);
                platine.umriss.1 = b;
            }
            ui.separator();
            if ui
                .button("⟳ Aus Schaltplan übernehmen")
                .on_hover_text("Bauteile und Netze der gewählten Blätter auf die Platine holen")
                .clicked()
            {
                jetzt = true;
            }
        });
        self.platine_pruefen(ui.ctx(), vorher);
        if jetzt {
            self.platine_uebernehmen();
        }
    }

    /// Rechte Spalte: Ergebnis der Übernahme und Netze.
    fn platine_bericht(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("platine_bericht")
            .max_height(300.0)
            .show(ui, |ui| {
                if let Some(b) = &self.platinen.bericht {
                    ui.strong("Übernahme");
                    let zeile = |ui: &mut egui::Ui, titel: &str, liste: &[String]| {
                        if !liste.is_empty() {
                            ui.label(format!("{titel}: {}", liste.join(", ")));
                        }
                    };
                    zeile(ui, "Neu", &b.neu);
                    zeile(ui, "Geändert", &b.geaendert);
                    zeile(ui, "Entfernt", &b.entfernt);
                    let warn = ui.visuals().warn_fg_color;
                    if !b.ohne_footprint.is_empty() {
                        let t = format!("Ohne Footprint: {}", b.ohne_footprint.join(", "));
                        ui.colored_label(warn, t);
                    }
                    for (k, fp) in &b.standard {
                        ui.weak(format!("{k}: Standard {fp}"));
                    }
                    for h in &b.hinweise {
                        ui.colored_label(warn, format!("⚠ {h}"));
                    }
                    ui.separator();
                }
                let Some(p) = &self.projekt.platine else {
                    return;
                };
                self.platinen.rechnung.aktualisieren(p);
                let fehler = &self.platinen.rechnung.platzfehler;
                ui.strong("Platzierung");
                if fehler.is_empty() {
                    ui.colored_label(egui::Color32::from_rgb(80, 180, 80), "✔ in Ordnung");
                }
                for f in fehler {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {f}"));
                }
                ui.separator();
                ui.strong("Netze");
                egui::Grid::new("platine_netze")
                    .striped(true)
                    .show(ui, |ui| {
                        for (netz, pads) in &self.platinen.rechnung.netze {
                            ui.monospace(netz);
                            ui.label(pads.join(", "));
                            ui.end_row();
                        }
                    });
            });
    }

    /// Zweite Zeile: Raster, Lagen, Dicke, Werkzeuge für das markierte Teil.
    fn platine_werkzeuge(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.projekt.platine.as_ref() else {
            return;
        };
        let (mut lagen, mut dicke) = (p.lagen, p.dicke.als_mm());
        let auswahl = self.platinen.flaeche.auswahl.clone();
        let mut aktion: Option<fn(&mut Platine, usize)> = None;
        let mut anordnen = false;
        let mut exportieren = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Raster:");
            egui::ComboBox::from_id_salt("platine_raster")
                .selected_text(format!("{} mm", self.platinen.flaeche.raster))
                .show_ui(ui, |ui| {
                    for r in RASTER {
                        ui.selectable_value(
                            &mut self.platinen.flaeche.raster,
                            r,
                            format!("{r} mm"),
                        );
                    }
                });
            ui.label("Lagen:");
            egui::ComboBox::from_id_salt("platine_lagen")
                .selected_text(lagen.to_string())
                .show_ui(ui, |ui| {
                    for l in [1u8, 2, 4] {
                        ui.selectable_value(&mut lagen, l, l.to_string());
                    }
                });
            ui.label("Dicke:");
            egui::ComboBox::from_id_salt("platine_dicke")
                .selected_text(format!("{dicke} mm"))
                .show_ui(ui, |ui| {
                    for d in [0.8, 1.0, 1.2, 1.6, 2.0] {
                        ui.selectable_value(&mut dicke, d, format!("{d} mm"));
                    }
                });
            ui.separator();
            let hat = auswahl.is_some();
            let k = auswahl.as_deref().unwrap_or("–");
            ui.label(format!("Markiert: {k}"));
            if ui
                .add_enabled(hat, egui::Button::new("⟲ Drehen (R)"))
                .clicked()
            {
                aktion = Some(drehen);
            }
            if ui
                .add_enabled(hat, egui::Button::new("Seite wechseln (F)"))
                .on_hover_text("Oberseite ↔ Unterseite")
                .clicked()
            {
                aktion = Some(seite_wechseln);
            }
            ui.separator();
            if ui
                .button("Alle auf die Platine")
                .on_hover_text("Alle Teile neu in Reihen auf die Platine legen")
                .clicked()
            {
                anordnen = true;
            }
            if ui.button("Alles zeigen").clicked() {
                self.platinen.flaeche.ansicht = None;
            }
            ui.separator();
            exportieren = export_knopf(ui, self.platinen.export_meldung.as_ref());
        });
        if let Some(e) = exportieren {
            self.platine_export(e);
            return;
        }
        let alt = (p.lagen, p.dicke);
        let neu = (lagen, Laenge::mm_f(dicke));
        if alt != neu || aktion.is_some() || anordnen {
            self.verlauf.merken(&self.projekt);
            if let Some(p) = self.projekt.platine.as_mut() {
                (p.lagen, p.dicke) = neu;
                if let (Some(a), Some(i)) = (aktion, auswahl.and_then(|k| index_von(p, &k))) {
                    a(p, i);
                }
                if anordnen {
                    alle_anordnen(p);
                    self.platinen.flaeche.ansicht = None;
                }
            }
            self.geaendert = true;
        }
    }
}
