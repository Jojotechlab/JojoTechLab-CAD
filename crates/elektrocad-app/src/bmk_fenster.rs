//! Fenster "Betriebsmittel": alle Geräte mit Kennzeichen (IEC 81346),
//! Hinweise zur Schreibweise, neu nummerieren, Anlage/Ort je Blatt setzen.

use eframe::egui;

use modul_schrank::bmk;

use crate::gemerkt::Gemerkt;
use crate::tabelle::Tabelle;

/// Zustand des Fensters.
#[derive(Default)]
pub struct BmkFenster {
    pub offen: bool,
    /// Text für Anlage (=) und Ort (+) des aktuellen Blatts
    pub anlage: String,
    pub ort: String,
    /// Geplante Umbenennungen (Vorschau), noch nicht ausgeführt
    pub vorschau: Vec<bmk::Umbenennung>,
    pub meldung: Option<String>,
    liste: Gemerkt<(Vec<bmk::Geraet>, Vec<bmk::BmkBefund>)>,
    tabelle: Tabelle,
}

impl BmkFenster {
    pub fn neu() -> BmkFenster {
        BmkFenster {
            offen: std::env::var("ELEKTROCAD_BMK").is_ok(),
            ..BmkFenster::default()
        }
    }
}

impl super::ElektroCadApp {
    pub(crate) fn bmk_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.bmk.offen;
        egui::Window::new("Betriebsmittel (IEC 81346)")
            .open(&mut offen)
            .default_width(720.0)
            .show(ctx, |ui| self.bmk_zeigen(ui));
        self.bmk.offen = offen;
    }

    fn bmk_zeigen(&mut self, ui: &mut egui::Ui) {
        let nummer = self.plan_nummer();
        let rechnen = || (bmk::uebersicht(&self.projekt), bmk::pruefen(&self.projekt));
        let gerechnet = self.bmk.liste.holen(nummer, rechnen);
        let (liste, befunde) = &*gerechnet;
        ui.label(format!(
            "{} Geräte · Aufbau: =Anlage +Ort -Gerät :Anschluss",
            liste.len()
        ));
        egui::ScrollArea::vertical()
            .id_salt("bmk_liste")
            .max_height(300.0)
            .show(ui, |ui| {
                let kopf = ["Kennzeichen", "Aufgabe", "Teile", "Blätter", "Symbole"];
                let zelle = |ui: &mut egui::Ui, z: usize, s: usize| {
                    let g = &liste[z];
                    match s {
                        0 => ui.monospace(&g.kennzeichen),
                        1 if g.aufgabe.is_empty() => {
                            ui.colored_label(ui.visuals().warn_fg_color, "?")
                        }
                        1 => ui.label(&g.aufgabe),
                        2 => ui.label(g.teile.to_string()),
                        3 => {
                            let b: Vec<String> = g.blaetter.iter().map(usize::to_string).collect();
                            ui.label(b.join(", "))
                        }
                        _ => {
                            let mut s = g.symbole.join(", ");
                            if let Some(v) = &g.vorschlag {
                                s.push_str(&format!("  (Symbol schlägt {v} vor)"));
                            }
                            ui.weak(s)
                        }
                    };
                };
                self.bmk.tabelle.zeigen(ui, &kopf, liste.len(), zelle);
            });

        if !befunde.is_empty() {
            ui.separator();
            for b in befunde {
                let farbe = if b.warnung {
                    ui.visuals().warn_fg_color
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.colored_label(farbe, format!("Blatt {}: {}", b.blatt, b.text));
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Neu nummerieren …")
                .on_hover_text("Geräte in Lese-Reihenfolge zählen: Blatt, Spalte, Zeile")
                .clicked()
            {
                self.bmk.vorschau = bmk::nummerieren_plan(&self.projekt);
                self.bmk.meldung = self
                    .bmk
                    .vorschau
                    .is_empty()
                    .then(|| "Nummern sind schon in Ordnung.".to_string());
            }
        });
        let blatt_nr = self.projekt.blatt_nummer(self.blatt).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(format!("Blatt {blatt_nr}:  ="));
            ui.add(egui::TextEdit::singleline(&mut self.bmk.anlage).desired_width(60.0))
                .on_hover_text("Anlage / Funktion, z. B. A1 (leer = entfernen)");
            ui.label("+");
            ui.add(egui::TextEdit::singleline(&mut self.bmk.ort).desired_width(60.0))
                .on_hover_text("Ort, z. B. S1 für Schrank 1 (leer = entfernen)");
            if ui
                .button("Für alle Geräte des Blatts …")
                .on_hover_text("Anlage und Ort vor jedes Kennzeichen auf diesem Blatt setzen")
                .clicked()
            {
                match bmk::anlage_ort_plan(
                    &self.projekt,
                    self.blatt,
                    &self.bmk.anlage,
                    &self.bmk.ort,
                ) {
                    Ok(plan) => {
                        self.bmk.meldung = plan.is_empty().then(|| "Nichts zu ändern.".to_string());
                        self.bmk.vorschau = plan;
                    }
                    Err(e) => self.bmk.meldung = Some(format!("Anlage/Ort: {e}")),
                }
            }
        });

        if !self.bmk.vorschau.is_empty() {
            ui.separator();
            ui.strong(format!("Vorschau: {} Änderungen", self.bmk.vorschau.len()));
            egui::ScrollArea::vertical()
                .id_salt("bmk_vorschau")
                .max_height(160.0)
                .show(ui, |ui| {
                    for u in &self.bmk.vorschau {
                        ui.monospace(format!("{:<14} -> {}", u.alt, u.neu));
                    }
                });
            ui.horizontal(|ui| {
                if ui.button("Ausführen").clicked() {
                    let konflikte = bmk::plan_konflikte(&self.projekt, &self.bmk.vorschau);
                    if konflikte.is_empty() {
                        self.verlauf.merken(&self.projekt);
                        bmk::anwenden(&mut self.projekt, &self.bmk.vorschau);
                        self.geaendert = true;
                        self.bmk.meldung = Some(format!(
                            "{} Bauteile umbenannt (Rückgängig mit Strg+Z).",
                            self.bmk.vorschau.len()
                        ));
                        self.bmk.vorschau.clear();
                    } else {
                        self.bmk.meldung = Some(format!(
                            "Nicht möglich, Anschlüsse wären doppelt: {}",
                            konflikte.join(", ")
                        ));
                    }
                }
                if ui.button("Abbrechen").clicked() {
                    self.bmk.vorschau.clear();
                }
            });
        }
        if let Some(m) = &self.bmk.meldung {
            ui.label(m);
        }
        ui.weak(
            "Kennbuchstaben nach IEC 81346-2, z. B. K = Signale verarbeiten, Q = Energie schalten.",
        );
    }
}
