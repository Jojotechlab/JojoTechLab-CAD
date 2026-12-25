//! DRC/ERC im Fenster Platine (Etappe P5): Knopf, Liste, Markierungen.
//!
//! Das Ergebnis gilt für den Stand beim Prüfen. Ändert sich die Platine,
//! steht „veraltet“ dran und die Markierungen werden blass.

use eframe::egui::{self, Color32, Pos2, Stroke};

use ecad_core::{Platine, Punkt};
use modul_platine::drc::{Befund, Schwere, pruefen};

/// Letzte Prüfung.
#[derive(Default)]
pub struct DrcStand {
    /// Platine beim Prüfen (zum Vergleich) und Ergebnis
    pub ergebnis: Option<(Platine, Vec<Befund>)>,
    /// Gewählter Befund (Index in der Liste)
    pub wahl: Option<usize>,
}

const ROT: Color32 = Color32::from_rgb(235, 60, 50);
const GELB: Color32 = Color32::from_rgb(230, 180, 40);

fn farbe(s: Schwere) -> Color32 {
    match s {
        Schwere::Fehler => ROT,
        Schwere::Warnung => GELB,
    }
}

impl DrcStand {
    /// Ist das Ergebnis noch aktuell?
    pub fn aktuell(&self, p: &Platine) -> bool {
        self.ergebnis.as_ref().is_some_and(|(alt, _)| alt == p)
    }
}

/// Kreise an den Fehlerstellen malen.
pub fn drc_markieren(
    maler: &egui::Painter,
    stand: &DrcStand,
    platine: &Platine,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
) {
    let Some((_, liste)) = &stand.ergebnis else {
        return;
    };
    let blass = !stand.aktuell(platine);
    for (i, b) in liste.iter().enumerate() {
        let Some(ort) = b.ort else {
            continue;
        };
        let mut f = farbe(b.schwere);
        if blass {
            f = f.gamma_multiply(0.35);
        }
        let gewaehlt = stand.wahl == Some(i);
        let r: f32 = if gewaehlt { 14.0 } else { 8.0 };
        let dicke: f32 = if gewaehlt { 3.0 } else { 1.5 };
        maler.circle_stroke(zu_bild(ort), r, Stroke::new(dicke, f));
    }
}

impl super::ElektroCadApp {
    /// Knopf in der Werkzeugleiste oben: passendes Werkzeug im Fenster Platine.
    pub(crate) fn platine_werkzeug_waehlen(&mut self, name: &str) {
        use crate::platine_routen::PlatinenWerkzeug as W;
        let r = &mut self.platinen.flaeche.routen;
        match name {
            "Leiterbahn" => r.werkzeug = W::Leiterbahn,
            "Via" => r.werkzeug = W::Via,
            "DRC" => self.platine_drc_starten(),
            _ => {}
        }
    }

    /// Prüfung starten (Knopf im Fenster oder Werkzeug "DRC").
    pub(crate) fn platine_drc_starten(&mut self) {
        if let Some(p) = &self.projekt.platine {
            let liste = pruefen(p);
            self.platinen.drc = DrcStand {
                ergebnis: Some((p.clone(), liste)),
                wahl: None,
            };
        }
    }

    /// Abschnitt "DRC / ERC" in der rechten Spalte.
    pub(crate) fn platine_drc_bericht(&mut self, ui: &mut egui::Ui) {
        let Some(p) = &self.projekt.platine else {
            return;
        };
        let aktuell = self.platinen.drc.aktuell(p);
        let mut starten = false;
        let mut hin: Option<(usize, Punkt)> = None;
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("DRC / ERC");
            starten = ui
                .button("Prüfen")
                .on_hover_text("Abstände, Breiten, Rand, Vias und offene Verbindungen prüfen")
                .clicked();
        });
        match &self.platinen.drc.ergebnis {
            None => {
                ui.weak("Noch nicht geprüft.");
            }
            Some((_, liste)) => {
                let fehler = liste
                    .iter()
                    .filter(|b| b.schwere == Schwere::Fehler)
                    .count();
                let warn = liste.len() - fehler;
                let mut kopf = format!("{fehler} Fehler, {warn} Warnungen");
                if !aktuell {
                    kopf.push_str(" (veraltet, neu prüfen)");
                }
                if liste.is_empty() {
                    let gruen = Color32::from_rgb(80, 180, 80);
                    ui.colored_label(gruen, "✔ nichts gefunden");
                } else {
                    ui.label(kopf);
                }
                egui::ScrollArea::vertical()
                    .id_salt("platine_drc")
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for (i, b) in liste.iter().enumerate() {
                            let zeichen = match b.schwere {
                                Schwere::Fehler => "✖",
                                Schwere::Warnung => "⚠",
                            };
                            let text = egui::RichText::new(format!("{zeichen} {}", b.text))
                                .color(farbe(b.schwere));
                            let gewaehlt = self.platinen.drc.wahl == Some(i);
                            if ui.selectable_label(gewaehlt, text).clicked()
                                && let Some(o) = b.ort
                            {
                                hin = Some((i, o));
                            }
                        }
                    });
            }
        }
        ui.weak("Hilfsmittel: eine leere Liste heißt nicht „sicher“.");
        if starten {
            self.platine_drc_starten();
        }
        if let Some((i, o)) = hin {
            // Ansicht auf die Stelle schieben, Zoom bleibt
            self.platinen.drc.wahl = Some(i);
            if let Some((_, m)) = self.platinen.flaeche.ansicht {
                self.platinen.flaeche.ansicht = Some(((o.x.als_mm(), o.y.als_mm()), m));
            }
        }
    }
}
