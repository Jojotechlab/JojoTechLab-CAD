//! Fenster "Kabel": Kabel anlegen/ändern/löschen, Aderliste automatisch, CSV.

use eframe::egui;

use ecad_core::Kabel;
use modul_schrank::{bmk, kabel};

use crate::gemerkt::Gemerkt;

/// Zustand des Fensters.
#[derive(Default)]
pub struct KabelFenster {
    pub offen: bool,
    /// Gewähltes Kabel (Kennzeichen), `None` = neues Kabel
    pub wahl: Option<String>,
    /// Eingabefelder
    pub entwurf: Kabel,
    pub meldung: Option<String>,
    /// Belegte Adern je Kabel
    belegt: Gemerkt<Vec<usize>>,
    /// Kennzeichen aller Geräte (zur Auswahl)
    geraete: Gemerkt<Vec<String>>,
    /// Adern zum Entwurf
    adern: Gemerkt<kabel::Aderliste>,
    adern_zu: Kabel,
}

impl KabelFenster {
    pub fn neu() -> KabelFenster {
        KabelFenster {
            offen: std::env::var("ELEKTROCAD_KABEL").is_ok(),
            ..KabelFenster::default()
        }
    }
}

impl super::ElektroCadApp {
    pub(crate) fn kabel_fenster(&mut self, ctx: &egui::Context) {
        // Beim ersten Öffnen das erste Kabel zeigen
        if self.kabel.offen
            && self.kabel.wahl.is_none()
            && self.kabel.entwurf.kennzeichen.is_empty()
        {
            match self.projekt.kabel.first() {
                Some(k) => {
                    self.kabel.wahl = Some(k.kennzeichen.clone());
                    self.kabel.entwurf = k.clone();
                }
                None => self.kabel.entwurf.kennzeichen = kabel::naechstes(&self.projekt),
            }
        }
        let mut offen = self.kabel.offen;
        egui::Window::new("Kabel")
            .open(&mut offen)
            .default_width(760.0)
            .show(ctx, |ui| self.kabel_zeigen(ui));
        self.kabel.offen = offen;
    }

    fn kabel_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            // Links: Liste der Kabel
            ui.vertical(|ui| {
                ui.set_width(170.0);
                ui.strong(format!("{} Kabel", self.projekt.kabel.len()));
                let liste = self.projekt.kabel.clone();
                // Netze sind schon berechnet: nicht für jedes Kabel neu rechnen
                let nummer = self.plan_nummer();
                let belegt = self.kabel.belegt.holen(nummer, || {
                    self.netz_speicher.aktualisieren(&self.projekt);
                    let netze = self.netz_speicher.listen();
                    let plan = kabel::Aderplan::neu(&self.projekt, netze);
                    liste.iter().map(|k| plan.adern(k).belegt).collect()
                });
                for (k, belegt) in liste.iter().zip(belegt.iter()) {
                    let aktiv = self.kabel.wahl.as_deref() == Some(&k.kennzeichen);
                    if ui
                        .selectable_label(
                            aktiv,
                            format!("{}  {} -> {}  ({belegt})", k.kennzeichen, k.von, k.nach),
                        )
                        .clicked()
                    {
                        self.kabel.wahl = Some(k.kennzeichen.clone());
                        self.kabel.entwurf = k.clone();
                        self.kabel.meldung = None;
                    }
                }
                if ui.button("+ Neues Kabel").clicked() {
                    self.kabel.wahl = None;
                    self.kabel.entwurf = Kabel {
                        kennzeichen: kabel::naechstes(&self.projekt),
                        ..Kabel::default()
                    };
                    self.kabel.meldung = None;
                }
            });
            ui.separator();
            // Rechts: Eingabe und Aderliste
            ui.vertical(|ui| self.kabel_bearbeiten(ui));
        });
    }

    fn kabel_bearbeiten(&mut self, ui: &mut egui::Ui) {
        let nummer = self.plan_nummer();
        let geraete = self.kabel.geraete.holen(nummer, || {
            let alle = bmk::uebersicht(&self.projekt).into_iter();
            alle.map(|g| g.kennzeichen).collect()
        });
        egui::Grid::new("kabel_eingabe")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Kennzeichen");
                ui.text_edit_singleline(&mut self.kabel.entwurf.kennzeichen);
                ui.end_row();
                ui.label("Typ");
                ui.add(
                    egui::TextEdit::singleline(&mut self.kabel.entwurf.typ)
                        .hint_text("z. B. ÖLFLEX 4G1,5"),
                );
                ui.end_row();
                for (name, wert) in [("von", 0), ("nach", 1)] {
                    ui.label(name);
                    let feld = if wert == 0 {
                        &mut self.kabel.entwurf.von
                    } else {
                        &mut self.kabel.entwurf.nach
                    };
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(feld).desired_width(90.0));
                        egui::ComboBox::from_id_salt(("kabel_geraet", name))
                            .selected_text("Gerät …")
                            .show_ui(ui, |ui| {
                                for g in geraete.iter() {
                                    if ui.selectable_label(feld == g, g).clicked() {
                                        *feld = g.clone();
                                    }
                                }
                            });
                    });
                    ui.end_row();
                }
                ui.label("Länge");
                ui.add(
                    egui::TextEdit::singleline(&mut self.kabel.entwurf.laenge)
                        .hint_text("z. B. 10 m"),
                );
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let text = if self.kabel.wahl.is_some() {
                "Übernehmen"
            } else {
                "Anlegen"
            };
            if ui.button(text).clicked() {
                let vorher = self.projekt.clone();
                let neu = self.kabel.entwurf.clone();
                let ergebnis = match &self.kabel.wahl {
                    Some(alt) => kabel::aendern(&mut self.projekt, alt, neu.clone()),
                    None => kabel::anlegen(&mut self.projekt, neu.clone()),
                };
                match ergebnis {
                    Ok(()) => {
                        self.verlauf.merken(&vorher);
                        self.geaendert = true;
                        self.kabel.wahl = Some(neu.kennzeichen);
                        self.kabel.meldung = Some("Gespeichert.".into());
                    }
                    Err(e) => self.kabel.meldung = Some(e.to_string()),
                }
            }
            if let Some(alt) = self.kabel.wahl.clone()
                && ui.button("Löschen").clicked()
            {
                let vorher = self.projekt.clone();
                if kabel::loeschen(&mut self.projekt, &alt).is_ok() {
                    self.verlauf.merken(&vorher);
                    self.geaendert = true;
                    self.kabel.wahl = None;
                    self.kabel.entwurf = Kabel {
                        kennzeichen: kabel::naechstes(&self.projekt),
                        ..Kabel::default()
                    };
                    self.kabel.meldung =
                        Some(format!("Kabel {alt} gelöscht (Strg+Z holt es zurück)."));
                }
            }
            if ui.button("Kabelplan als CSV").clicked() {
                self.kabel.meldung = Some(self.csv_speichern("kabel"));
            }
            if ui
                .button("CSV einlesen …")
                .on_hover_text("Spalten: Kabel; Typ; Von; Nach; Länge")
                .clicked()
                && let Some(m) = self.csv_einlesen(modul_schrank::einlesen::kabel)
            {
                self.kabel.meldung = Some(m);
            }
        });
        if let Some(m) = &self.kabel.meldung {
            ui.label(m);
        }
        ui.separator();
        // Aderliste für den Entwurf (zeigt sofort, was der Plan hergibt)
        if self.kabel.adern_zu != self.kabel.entwurf {
            self.kabel.adern_zu = self.kabel.entwurf.clone();
            self.kabel.adern = Gemerkt::default();
        }
        let nummer = self.plan_nummer();
        let liste = self.kabel.adern.holen(nummer, || {
            self.netz_speicher.aktualisieren(&self.projekt);
            let netze = self.netz_speicher.listen();
            kabel::Aderplan::neu(&self.projekt, netze).adern(&self.kabel.adern_zu)
        });
        let gesamt = self
            .kabel
            .entwurf
            .aufbau()
            .map(|a| a.adern.to_string())
            .unwrap_or("?".into());
        ui.strong(format!("Adern: {} von {gesamt} belegt", liste.belegt));
        egui::Grid::new("kabel_adern")
            .striped(true)
            .num_columns(3)
            .show(ui, |ui| {
                for kopf in ["Ader", "von", "nach"] {
                    ui.strong(kopf);
                }
                ui.end_row();
                for a in &liste.adern {
                    if a.kennung == "GNYE" {
                        ui.colored_label(egui::Color32::from_rgb(80, 180, 60), "GNYE");
                    } else {
                        ui.monospace(&a.kennung);
                    }
                    if a.von.is_empty() {
                        ui.weak("Reserve");
                    } else {
                        ui.label(&a.von);
                    }
                    ui.label(&a.nach);
                    ui.end_row();
                }
            });
        for (warnung, text) in &liste.befunde {
            let farbe = if *warnung {
                ui.visuals().warn_fg_color
            } else {
                ui.visuals().weak_text_color()
            };
            ui.colored_label(farbe, text);
        }
        ui.weak("Adern werden aus dem Plan berechnet: jede Verbindung von -> nach braucht eine Ader, PE die grün-gelbe.");
    }
}
