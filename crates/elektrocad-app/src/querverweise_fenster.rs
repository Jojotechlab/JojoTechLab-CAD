//! Fenster "Querverweise": alle Kontakte, Unterbrechungen und Schienen-Enden
//! mit automatischem Verweis, Hand-Eintrag und Stand. Klick auf den Ort = zum Blatt.

use eframe::egui;

use modul_schrank::querverweise::{self, Stand};

use crate::gemerkt::Gemerkt;
use crate::tabelle::Tabelle;

/// Zustand des Fensters.
#[derive(Default)]
pub struct QuerverweiseFenster {
    pub offen: bool,
    pub meldung: Option<String>,
    /// Nur Einträge zeigen, die Aufmerksamkeit brauchen
    pub nur_probleme: bool,
    liste: Gemerkt<Vec<querverweise::Querverweis>>,
    tabelle: Tabelle,
}

impl QuerverweiseFenster {
    pub fn neu() -> QuerverweiseFenster {
        // ELEKTROCAD_QUERVERWEISE=1 öffnet das Fenster, =probleme mit Filter
        let env = std::env::var("ELEKTROCAD_QUERVERWEISE").ok();
        QuerverweiseFenster {
            offen: env.is_some(),
            ..Default::default()
        }
    }
}

impl super::ElektroCadApp {
    pub(crate) fn querverweise_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.querverweis_fenster.offen;
        egui::Window::new("Querverweise")
            .open(&mut offen)
            .default_width(640.0)
            .show(ctx, |ui| self.querverweise_zeigen(ui));
        self.querverweis_fenster.offen = offen;
    }

    fn querverweise_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .button("Abweichende zurücksetzen")
                .on_hover_text("Hand-Einträge, die nicht zur Automatik passen, löschen")
                .clicked()
            {
                self.verweise_zuruecksetzen(false);
            }
            if ui
                .button("Alle auf automatisch")
                .on_hover_text("Alle Hand-Einträge löschen (auch \"-\" = ausgeblendet)")
                .clicked()
            {
                self.verweise_zuruecksetzen(true);
            }
            if ui.button("Als CSV speichern").clicked() {
                self.querverweis_fenster.meldung = Some(self.csv_speichern("querverweise"));
            }
            ui.checkbox(&mut self.querverweis_fenster.nur_probleme, "nur Probleme");
        });
        if let Some(m) = &self.querverweis_fenster.meldung {
            ui.label(m);
        }
        ui.separator();
        let nur = self.querverweis_fenster.nur_probleme;
        let nummer = self.plan_nummer();
        let rechnen = || querverweise::uebersicht(&self.projekt);
        let alle = self.querverweis_fenster.liste.holen(nummer, rechnen);
        let liste: Vec<_> = alle
            .iter()
            .filter(|q| !nur || matches!(q.stand, Stand::Abweichend | Stand::Fehlt))
            .collect();
        let mut ziel = None;
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .show(ui, |ui| {
                let kopf = ["Ort", "Art", "Name", "Angezeigt", "Automatisch", "Stand"];
                let zelle = |ui: &mut egui::Ui, z: usize, s: usize| {
                    let q = liste[z];
                    match s {
                        0 => {
                            let r = ui.link(&q.ort).on_hover_text("Zum Blatt");
                            if r.clicked() {
                                ziel = Some(q.blatt);
                            }
                            r
                        }
                        1 => ui.label(q.art.name()),
                        2 => ui.monospace(&q.name),
                        3 => ui.label(&q.angezeigt),
                        4 => ui.weak(&q.auto),
                        _ => {
                            let farbe = match q.stand {
                                Stand::Abweichend | Stand::Fehlt => ui.visuals().warn_fg_color,
                                Stand::Hand | Stand::Aus => egui::Color32::from_rgb(30, 90, 200),
                                Stand::Auto => ui.visuals().text_color(),
                            };
                            ui.colored_label(farbe, q.stand.name())
                        }
                    };
                };
                let tabelle = &mut self.querverweis_fenster.tabelle;
                tabelle.zeigen(ui, &kopf, liste.len(), zelle);
            });
        if let Some(nr) = ziel
            && let Some(b) = self.projekt.blaetter.get(nr - 1)
        {
            self.blatt_wechseln(b.id);
        }
        ui.weak("Von Hand ändern: Teil anklicken, rechts unter \"Querverweise\". Leer = automatisch, \"-\" = aus.");
    }

    fn verweise_zuruecksetzen(&mut self, alle: bool) {
        let vorher = self.projekt.clone();
        let n = querverweise::zuruecksetzen(&mut self.projekt, alle);
        if n > 0 {
            self.verlauf.merken(&vorher);
            self.geaendert = true;
        }
        self.querverweis_fenster.meldung =
            Some(format!("{n} Querverweise auf automatisch gesetzt."));
    }
}
