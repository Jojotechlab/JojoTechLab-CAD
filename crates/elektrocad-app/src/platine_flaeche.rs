//! Zeichenfläche der Platine (Etappe P3 Platzieren).
//!
//! Bedienung:
//! - Linke Maus auf Teil: markieren und ziehen (rastet auf dem Raster ein)
//! - R = drehen, F = auf die andere Seite, Pfeiltasten = einen Rasterschritt
//! - Mausrad = Zoom, rechte/mittlere Maus ziehen = Ansicht verschieben
//! - Doppelklick auf freie Fläche = alles zeigen
//! - Werkzeuge Leiterbahn und Via: siehe `platine_routen`

use eframe::egui;
use egui::{Pos2, Sense, Vec2};

use ecad_core::{Laenge, Punkt};
use modul_platine::platzieren::{
    Platzfehler, drehen, index_von, seite_wechseln, teil_bei, verschieben,
};

use crate::platine_bild::{Markierung, einpassen, platine_malen};
use crate::platine_drc::drc_markieren;
use crate::platine_kupfer_bild::vorschau_malen;
use crate::platine_routen::{PlatinenWerkzeug, Routen};

/// Ansicht und Bedienung der Platinen-Fläche.
pub struct PlatinenFlaeche {
    /// Mitte der Ansicht in mm und Pixel pro mm (`None` = einpassen)
    pub ansicht: Option<((f64, f64), f32)>,
    /// Markiertes Teil (Kennzeichen, bleibt bei Übernahme gültig)
    pub auswahl: Option<String>,
    /// Gezogenes Teil: Abstand Maus → Teilmitte in mm
    ziehen: Option<(f64, f64)>,
    /// Fangraster in mm
    pub raster: f64,
    /// Maus über der Fläche (dann gelten die Tasten hier, nicht im Schaltplan)
    pub maus_drauf: bool,
    /// Mausposition in mm (für die Anzeige)
    pub maus_mm: Option<(f64, f64)>,
    /// Werkzeug, Lage, laufende Leiterbahn
    pub routen: Routen,
}

impl Default for PlatinenFlaeche {
    fn default() -> PlatinenFlaeche {
        PlatinenFlaeche {
            ansicht: None,
            auswahl: None,
            ziehen: None,
            raster: 1.27,
            maus_drauf: false,
            maus_mm: None,
            routen: Routen::default(),
        }
    }
}

/// Mögliche Fangraster in mm.
pub const RASTER: [f64; 5] = [0.1, 0.5, 1.0, 1.27, 2.54];

impl super::ElektroCadApp {
    /// Fläche zeichnen und bedienen.
    pub(crate) fn platine_flaeche(&mut self, ui: &mut egui::Ui, groesse: Vec2) {
        let (rect, antwort) = ui.allocate_exact_size(groesse, Sense::click_and_drag());
        let Some(platine) = self.projekt.platine.as_ref() else {
            return;
        };
        let f = &mut self.platinen.flaeche;
        let ((mx, my), massstab) = *f.ansicht.get_or_insert_with(|| einpassen(platine, rect));
        let c = rect.center();
        let zu_bild = move |p: Punkt| {
            Pos2::new(
                c.x + (p.x.als_mm() - mx) as f32 * massstab,
                c.y + (p.y.als_mm() - my) as f32 * massstab,
            )
        };
        let zu_welt = move |q: Pos2| {
            (
                mx + ((q.x - c.x) / massstab) as f64,
                my + ((q.y - c.y) / massstab) as f64,
            )
        };
        f.maus_drauf = antwort.hovered() || antwort.dragged();
        f.maus_mm = antwort.hover_pos().map(zu_welt);

        // Zoom um die Maus, Verschieben mit rechter/mittlerer Taste
        if let (true, Some(maus)) = (antwort.hovered(), antwort.hover_pos()) {
            let rad = ui.input(|i| i.smooth_scroll_delta.y);
            if rad != 0.0 {
                let faktor = (rad * 0.003).exp();
                let neu = (massstab * faktor).clamp(0.5, 400.0);
                let (wx, wy) = zu_welt(maus);
                let nx = wx - ((maus.x - c.x) / neu) as f64;
                let ny = wy - ((maus.y - c.y) / neu) as f64;
                f.ansicht = Some(((nx, ny), neu));
            }
        }
        if antwort.dragged_by(egui::PointerButton::Secondary)
            || antwort.dragged_by(egui::PointerButton::Middle)
        {
            let d = antwort.drag_delta();
            let ((x, y), m) = f.ansicht.unwrap_or(((mx, my), massstab));
            f.ansicht = Some(((x - (d.x / m) as f64, y - (d.y / m) as f64), m));
        }
        if antwort.double_clicked() && f.routen.werkzeug == PlatinenWerkzeug::Auswahl {
            f.ansicht = None;
        }

        self.platine_ziehen(&antwort, &zu_welt);
        self.platine_tasten(ui);

        // Zeichnen
        let Some(platine) = self.projekt.platine.as_ref() else {
            return;
        };
        self.platinen.rechnung.aktualisieren(platine);
        let rechnung = &self.platinen.rechnung;
        let fehler: Vec<&str> = rechnung
            .platzfehler
            .iter()
            .flat_map(|e| match e {
                Platzfehler::Ausserhalb(k) => vec![k.as_str()],
                Platzfehler::Ueberlappung(a, b) => vec![a.as_str(), b.as_str()],
            })
            .collect();
        let auswahl = self
            .platinen
            .flaeche
            .auswahl
            .as_deref()
            .and_then(|k| index_von(platine, k));
        let r = &self.platinen.flaeche.routen;
        let markierung = Markierung {
            auswahl,
            bahn: r.bahn,
            via: r.via,
            lage: r.lage,
            fehler: &fehler,
        };
        let maler = ui.painter_at(rect);
        platine_malen(&maler, platine, rechnung, &zu_bild, massstab, &markierung);
        let raster = Laenge::mm_f(self.platinen.flaeche.raster);
        let maus = self.platinen.flaeche.maus_mm;
        let maus = maus.map(|(x, y)| Punkt::mm_f(x, y).auf_raster(raster));
        if let Some(b) = self.routen_vorschau(maus) {
            vorschau_malen(&maler, &b, &zu_bild, massstab);
        }
        if let Some(p) = &self.projekt.platine {
            drc_markieren(&maler, &self.platinen.drc, p, &zu_bild);
        }
    }

    /// Linke Maus: markieren und ziehen.
    fn platine_ziehen(&mut self, antwort: &egui::Response, zu_welt: &dyn Fn(Pos2) -> (f64, f64)) {
        let Some(maus) = antwort.interact_pointer_pos() else {
            self.platinen.flaeche.ziehen = None;
            return;
        };
        let (wx, wy) = zu_welt(maus);
        let raster = Laenge::mm_f(self.platinen.flaeche.raster);
        // Werkzeug Leiterbahn / Via: Klicks setzen Punkte
        if self.platinen.flaeche.routen.werkzeug != PlatinenWerkzeug::Auswahl {
            let p = Punkt::mm_f(wx, wy).auf_raster(raster);
            if antwort.double_clicked_by(egui::PointerButton::Primary) {
                self.platine_routen_klick(p, true);
            } else if antwort.clicked_by(egui::PointerButton::Primary) {
                self.platine_routen_klick(p, false);
            }
            return;
        }
        let links = antwort.drag_started_by(egui::PointerButton::Primary)
            || antwort.clicked_by(egui::PointerButton::Primary);
        if links && self.platine_kupfer_waehlen(Punkt::mm_f(wx, wy)) {
            // Bahn oder Via getroffen: kein Teil markieren
            self.platinen.flaeche.auswahl = None;
            self.platinen.flaeche.ziehen = None;
            return;
        }
        if links {
            let p = self.projekt.platine.as_ref();
            let treffer = p.and_then(|p| teil_bei(p, Punkt::mm_f(wx, wy)).map(|i| &p.teile[i]));
            self.platinen.flaeche.auswahl = treffer.map(|t| t.kennzeichen.clone());
            self.platinen.flaeche.ziehen = None;
            if let (Some(t), true) = (treffer, antwort.drag_started()) {
                let pos = t.lage.position;
                self.platinen.flaeche.ziehen = Some((wx - pos.x.als_mm(), wy - pos.y.als_mm()));
                // Ein Rückgängig-Schritt pro Ziehen
                self.verlauf.merken(&self.projekt);
            }
        }
        if let Some((dx, dy)) = self.platinen.flaeche.ziehen {
            if antwort.dragged_by(egui::PointerButton::Primary) {
                let ziel = Punkt::mm_f(wx - dx, wy - dy);
                self.platine_aendern(|p, i| verschieben(p, i, ziel, raster));
            }
            if antwort.drag_stopped() {
                self.platinen.flaeche.ziehen = None;
                self.geaendert = true;
            }
        }
    }

    /// R, F, Pfeiltasten (nur wenn die Maus über der Fläche ist).
    fn platine_tasten(&mut self, ui: &egui::Ui) {
        if !self.platinen.flaeche.maus_drauf || ui.ctx().wants_keyboard_input() {
            return;
        }
        // Rückgängig / Wiederholen auch hier (Schaltplan-Tasten sind aus)
        let (zurueck, vor) = ui.input(|i| {
            let strg = i.modifiers.command;
            let z = strg && i.key_pressed(egui::Key::Z);
            (
                z && !i.modifiers.shift,
                (z && i.modifiers.shift) || (strg && i.key_pressed(egui::Key::Y)),
            )
        });
        if zurueck || vor {
            self.rueckgaengig(vor);
            return;
        }
        if self.platine_routen_tasten(ui) {
            return;
        }
        let (r, f, dx, dy) = ui.input(|i| {
            let k = |t| i.key_pressed(t);
            let x = k(egui::Key::ArrowRight) as i32 - k(egui::Key::ArrowLeft) as i32;
            let y = k(egui::Key::ArrowDown) as i32 - k(egui::Key::ArrowUp) as i32;
            let r = k(egui::Key::R) && !i.modifiers.command;
            (r, k(egui::Key::F), x, y)
        });
        if !(r || f || dx != 0 || dy != 0) {
            return;
        }
        if self.platinen.flaeche.auswahl.is_none() {
            return;
        }
        self.verlauf.merken(&self.projekt);
        let schritt = self.platinen.flaeche.raster;
        self.platine_aendern(|p, i| {
            if r {
                drehen(p, i);
            }
            if f {
                seite_wechseln(p, i);
            }
            if dx != 0 || dy != 0 {
                let pos = p.teile[i].lage.position;
                let ziel = pos + Punkt::mm_f(dx as f64 * schritt, dy as f64 * schritt);
                verschieben(p, i, ziel, Laenge::NULL);
            }
        });
        self.geaendert = true;
    }

    /// Markiertes Teil ändern.
    fn platine_aendern(&mut self, aenderung: impl FnOnce(&mut ecad_core::Platine, usize)) {
        let k = self.platinen.flaeche.auswahl.clone();
        if let (Some(p), Some(k)) = (self.projekt.platine.as_mut(), k)
            && let Some(i) = index_von(p, &k)
        {
            aenderung(p, i);
            self.datei.ungespeichert = true;
        }
    }
}
