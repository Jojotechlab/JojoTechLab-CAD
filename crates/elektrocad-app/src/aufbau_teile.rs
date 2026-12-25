//! Schrank-Aufbau: Hutschienen und Kabelkanäle anlegen, ziehen, löschen.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind};

use ecad_core::aufbau::Montageplatte;
use modul_schrank::aufbau_bearbeiten::{self as ab, Griff, Teil};

/// Gewählte Schiene / gewählter Kanal und laufendes Ziehen.
#[derive(Default)]
pub(crate) struct TeileWahl {
    pub teil: Option<Teil>,
    /// (Griff, Startpunkt in mm, Platte beim Anfassen)
    zug: Option<(Griff, Pos2, Montageplatte)>,
}

fn zeiger(g: Griff) -> egui::CursorIcon {
    match (g.x, g.y) {
        (0, 0) => egui::CursorIcon::Grab,
        (_, 0) => egui::CursorIcon::ResizeHorizontal,
        (0, _) => egui::CursorIcon::ResizeVertical,
        (x, y) if x == y => egui::CursorIcon::ResizeNwSe,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}

impl super::ElektroCadApp {
    /// Maus auf der Platte, wenn sie kein Gerät trifft. `mm` = Mausposition,
    /// `start` = wo die Taste gedrückt wurde, `rand` = Greifbreite in mm.
    pub(crate) fn aufbau_teile_maus(
        &mut self,
        antwort: &egui::Response,
        mm: Pos2,
        start: Pos2,
        rand: f64,
    ) {
        let nr = self.aufbau.platte;
        let bei = |p: &Montageplatte, q: Pos2| ab::treffer(p, q.x as f64, q.y as f64, rand);
        if antwort.clicked() {
            self.aufbau.teile.teil = bei(&self.projekt.platten[nr], mm).map(|(t, _)| t);
        }
        if antwort.drag_started()
            && let Some((teil, griff)) = bei(&self.projekt.platten[nr], start)
        {
            self.verlauf.merken(&self.projekt);
            self.aufbau.wahl = None;
            self.aufbau.teile = TeileWahl {
                teil: Some(teil),
                zug: Some((griff, start, self.projekt.platten[nr].clone())),
            };
        }
        let w = &mut self.aufbau.teile;
        if let (Some(teil), Some((griff, von, vorher))) = (w.teil, &w.zug) {
            let d = mm - *von;
            let platte = &mut self.projekt.platten[nr];
            ab::ziehen(platte, vorher, teil, *griff, (d.x as f64, d.y as f64));
            self.geaendert = true;
            antwort.ctx.set_cursor_icon(zeiger(*griff));
            if antwort.drag_stopped() {
                w.zug = None;
            }
        } else if let Some((_, g)) = bei(&self.projekt.platten[nr], mm) {
            antwort.ctx.set_cursor_icon(zeiger(g));
        }
    }

    /// Rahmen um das gewählte Teil.
    pub(crate) fn aufbau_teil_markieren(
        &self,
        maler: &egui::Painter,
        zu: &dyn Fn(f64, f64) -> Pos2,
    ) {
        let platte = &self.projekt.platten[self.aufbau.platte];
        if let Some((l, o, r, u)) = self.aufbau.teile.teil.and_then(|t| ab::rechteck(platte, t)) {
            let strich = Stroke::new(2.5_f32, Color32::from_rgb(230, 120, 20));
            let r = Rect::from_min_max(zu(l, o), zu(r, u));
            maler.rect_stroke(r, 0.0, strich, StrokeKind::Outside);
        }
    }

    /// Rechts: neue Schiene / neuer Kanal, Maße des gewählten Teils.
    pub(crate) fn aufbau_teile_seite(&mut self, ui: &mut egui::Ui) {
        let nr = self.aufbau.platte;
        ui.horizontal(|ui| {
            if ui.button("+ Hutschiene").clicked() {
                self.verlauf.merken(&self.projekt);
                let t = ab::schiene_anlegen(&mut self.projekt.platten[nr]);
                self.teil_waehlen(t);
            }
            if ui.button("+ Kabelkanal").clicked() {
                self.verlauf.merken(&self.projekt);
                let t = ab::kanal_anlegen(&mut self.projekt.platten[nr]);
                self.teil_waehlen(t);
            }
        });
        let Some(teil) = self.aufbau.teile.teil else {
            ui.weak("Schiene oder Kanal: ziehen = verschieben, am Rand ziehen = Größe.");
            ui.separator();
            return;
        };
        // Nach Rückgängig kann das Teil weg sein
        let Some((mut l, mut o, mut r, mut u)) = ab::rechteck(&self.projekt.platten[nr], teil)
        else {
            self.aufbau.teile.teil = None;
            return;
        };
        let (b, h) = {
            let p = &self.projekt.platten[nr];
            (p.breite.als_mm(), p.hoehe.als_mm())
        };
        let schiene = matches!(teil, Teil::Schiene(_));
        ui.strong(match teil {
            Teil::Schiene(i) => format!("Hutschiene {}", i + 1),
            Teil::Kanal(i) => format!("Kabelkanal {}", i + 1),
        });
        let (mut fokus, mut neu) = (false, false);
        egui::Grid::new("aufbau_teil")
            .num_columns(4)
            .show(ui, |ui| {
                let mut feld = |ui: &mut egui::Ui, name: &str, w: &mut f64, ende: f64| {
                    ui.label(name);
                    let f = egui::DragValue::new(w).range(0.0..=ende).suffix(" mm");
                    let a = ui.add(f);
                    fokus |= a.gained_focus() || a.drag_started();
                    neu |= a.changed();
                };
                feld(ui, "links", &mut l, b);
                feld(ui, "rechts", &mut r, b);
                ui.end_row();
                feld(ui, "oben", &mut o, h);
                if !schiene {
                    feld(ui, "unten", &mut u, h);
                }
                ui.end_row();
            });
        if fokus {
            self.verlauf.merken(&self.projekt);
        }
        if neu {
            ab::masse_setzen(&mut self.projekt.platten[nr], teil, (l, o, r, u));
            self.geaendert = true;
        }
        if ui
            .button(if schiene {
                "Schiene löschen"
            } else {
                "Kanal löschen"
            })
            .clicked()
        {
            self.verlauf.merken(&self.projekt);
            ab::loeschen(&mut self.projekt.platten[nr], teil);
            self.aufbau.teile = TeileWahl::default();
            self.geaendert = true;
        }
        ui.separator();
    }

    fn teil_waehlen(&mut self, t: Teil) {
        self.aufbau.wahl = None;
        self.aufbau.teile = TeileWahl {
            teil: Some(t),
            zug: None,
        };
        self.geaendert = true;
    }
}
