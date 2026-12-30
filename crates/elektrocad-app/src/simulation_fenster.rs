//! Simulation: Plan durchklicken. Taster drücken, Schütze ziehen an.
//!
//! Solange das Fenster offen ist, wird nicht gezeichnet: Klicks bedienen die Geräte.

use std::collections::BTreeSet;

use super::*;
use modul_schrank::simulation::{Bedienung, Bild, Schaltung, Spannung, Zustand, geraet_bei};

#[derive(Default)]
pub(crate) struct SimulationFenster {
    pub offen: bool,
    zustand: Zustand,
    schaltung: gemerkt::Gemerkt<Schaltung>,
    pub bild: Bild,
    /// Taster, der gerade mit der Maus gehalten wird
    gehalten: Option<String>,
    /// Stand (Plan-Nummer, Zustand) von `bild`
    stand: Option<(Option<u64>, Zustand)>,
}

const ROT: Color32 = Color32::from_rgb(225, 40, 40);
const BLAU: Color32 = Color32::from_rgb(40, 110, 230);
const GRUEN: Color32 = Color32::from_rgb(30, 160, 60);

fn farbe(s: Spannung) -> Color32 {
    match s {
        Spannung::Aktiv => ROT,
        Spannung::Rueckleiter => BLAU,
        Spannung::Schutzleiter => GRUEN,
    }
}

impl SimulationFenster {
    /// Schalter umlegen oder rastendes Gerät betätigen.
    fn umlegen(&mut self, name: &str, b: Bedienung) {
        let menge = match b {
            Bedienung::Schalter => &mut self.zustand.aus,
            Bedienung::Taster | Bedienung::Rastend => &mut self.zustand.betaetigt,
        };
        if !menge.remove(name) {
            menge.insert(name.to_string());
        }
    }

    pub(crate) fn beenden(&mut self) {
        *self = SimulationFenster::default();
    }
}

impl ElektroCadApp {
    pub(crate) fn simulation_an(&self) -> bool {
        self.mehr.simulation.offen
    }

    fn schaltung(&mut self) -> std::rc::Rc<Schaltung> {
        let nummer = self.plan_nummer();
        self.mehr.simulation.schaltung.holen(nummer, || {
            self.netz_speicher.aktualisieren(&self.projekt);
            Schaltung::neu(&self.projekt, self.netz_speicher.listen())
        })
    }

    /// Einen Schritt rechnen. Gerechnet wird nur, wenn sich etwas geändert hat.
    fn simulation_rechnen(&mut self, sekunden: f64) {
        let schaltung = self.schaltung();
        let nummer = self.plan_nummer();
        let s = &mut self.mehr.simulation;
        let gleich = s
            .stand
            .as_ref()
            .is_some_and(|(n, z)| *n == nummer && *z == s.zustand);
        if gleich && !s.bild.zeit_laeuft {
            return;
        }
        // Beim ersten Bild und nach einem Klick läuft noch keine Zeit
        let dt = if gleich { sekunden } else { 0.0 };
        s.bild = schaltung.rechnen(&mut s.zustand, dt);
        s.stand = Some((nummer, s.zustand.clone()));
    }

    /// Maus auf der Zeichenfläche. `true` = Simulation läuft, nicht zeichnen.
    pub(crate) fn simulation_maus(&mut self, antwort: &egui::Response) -> bool {
        if !self.simulation_an() {
            return false;
        }
        let ctx = &antwort.ctx;
        let unten = ctx.input(|i| i.pointer.primary_down());
        let gedrueckt = antwort.hovered() && ctx.input(|i| i.pointer.primary_pressed());
        let halten = ctx.input(|i| i.modifiers.shift);
        let name = self.maus_welt.and_then(|p| match self.treffer_bei(p) {
            Some(Treffer::Bauteil(id)) => Some(geraet_bei(self.projekt.bauteil_nach_id(id)?, p)),
            _ => None,
        });
        let schaltung = self.schaltung();
        let art = name.as_ref().and_then(|n| schaltung.bedienung(n));
        if antwort.hovered() && art.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let s = &mut self.mehr.simulation;
        if let (true, Some(n), Some(b)) = (gedrueckt, name, art) {
            if b == Bedienung::Taster && !halten {
                // Ein festgehaltener Taster löst sich beim Klick
                if !s.zustand.betaetigt.remove(&n) {
                    s.zustand.betaetigt.insert(n.clone());
                    s.gehalten = Some(n);
                }
            } else {
                s.umlegen(&n, b);
            }
        }
        if !unten && let Some(n) = s.gehalten.take() {
            s.zustand.betaetigt.remove(&n);
        }
        true
    }

    pub(crate) fn simulation_fenster(&mut self, ctx: &egui::Context) {
        if !self.simulation_an() {
            return;
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.2) as f64;
        self.simulation_rechnen(dt);
        if self.mehr.simulation.bild.zeit_laeuft {
            ctx.request_repaint();
        }
        let mut offen = true;
        egui::Window::new("Simulation")
            .open(&mut offen)
            .default_width(300.0)
            .default_pos([ctx.screen_rect().right() - 640.0, 120.0])
            .show(ctx, |ui| self.simulation_zeigen(ui));
        if !offen || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.mehr.simulation.beenden();
        }
    }

    fn simulation_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.label("Klick auf ein Gerät im Plan bedient es.");
        ui.weak("Umschalt+Klick hält einen Taster gedrückt. Esc = Ende.");
        ui.horizontal(|ui| {
            for (s, t) in [
                (Spannung::Aktiv, "Spannung"),
                (Spannung::Rueckleiter, "N / 0 V"),
                (Spannung::Schutzleiter, "PE"),
            ] {
                farbfeld(ui, farbe(s));
                ui.label(t);
            }
        });
        for w in &self.mehr.simulation.bild.warnungen {
            ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {w}"));
        }
        ui.separator();
        // Alle bedienbaren Geräte, auch von anderen Blättern
        let schaltung = self.schaltung();
        let geraete = schaltung.bedienbar();
        if geraete.is_empty() {
            ui.weak("In diesem Plan gibt es keine Taster oder Schalter.");
        }
        let s = &self.mehr.simulation;
        let mut klick = None;
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, b) in &geraete {
                        let (an, tipp) = match b {
                            Bedienung::Schalter => (!s.zustand.aus.contains(*name), "Ein / Aus"),
                            _ => (s.zustand.betaetigt.contains(*name), "Betätigen"),
                        };
                        let knopf = ui.selectable_label(an, *name).on_hover_text(tipp);
                        if knopf.clicked() {
                            klick = Some((name.to_string(), *b));
                        }
                    }
                });
            });
        // Ein Gerät im Grundriss und im Stromlaufplan zählt einmal
        let mut an: BTreeSet<String> = BTreeSet::new();
        for t in self.projekt.blaetter.iter().flat_map(|b| &b.bauteile) {
            if let Some(text) = s.bild.an.get(&t.id) {
                an.insert(format!("{} {text}", t.kennzeichen));
            }
        }
        ui.separator();
        ui.strong("Eingeschaltet");
        ui.label(if an.is_empty() {
            "nichts".into()
        } else {
            an.into_iter().collect::<Vec<_>>().join(", ")
        });
        if ui.button("Alles zurücksetzen").clicked() {
            self.mehr.simulation.zustand = Zustand::default();
        }
        ui.weak("Nur zum Lernen, stark vereinfacht. Ersetzt keine Prüfung am echten Gerät.");
        if let Some((n, b)) = klick {
            self.mehr.simulation.umlegen(&n, b);
        }
    }

    /// Farben über den Plan legen. `platz_ab`: Unterkante der Texte je Bauteil.
    pub(crate) fn simulation_zeichnen(
        &self,
        maler: &egui::Painter,
        mitte: Pos2,
        platz_ab: &HashMap<Id, Laenge>,
    ) {
        if !self.simulation_an() {
            return;
        }
        let Some(b) = self.projekt.blatt(self.blatt) else {
            return;
        };
        let bild = &self.mehr.simulation.bild;
        let zu_bild = |p: Punkt| {
            let b = self.ansicht.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        let dick = self.ansicht.pixel(Laenge::mm_f(0.9)).clamp(3.0, 9.0);
        for l in &b.leitungen {
            if let Some(s) = bild.leitungen.get(&l.id) {
                let punkte = l.punkte.iter().map(|p| zu_bild(*p)).collect();
                let strich = Stroke::new(dick, farbe(*s).gamma_multiply(0.75));
                maler.add(egui::Shape::line(punkte, strich));
            }
        }
        let gelb = Color32::from_rgb(255, 190, 0);
        for t in &b.bauteile {
            let (lo, hi) = ecad_editor::auswahl::bauteil_grenzen(&self.projekt, t);
            let r = Rect::from_min_max(zu_bild(lo), zu_bild(hi)).expand(3.0);
            if let Some(text) = bild.an.get(&t.id) {
                maler.rect_filled(r, 4.0, gelb.gamma_multiply(0.35));
                maler.rect_stroke(r, 4.0, Stroke::new(2.0_f32, gelb), StrokeKind::Outside);
                // Rechts unter dem Kennzeichen stehen Wert und Querverweis: darunter schreiben
                let y = platz_ab.get(&t.id).copied().unwrap_or(t.lage.position.y);
                let frei = zu_bild(Punkt::neu(t.lage.position.x, y)).y;
                let ort = Pos2::new(r.center().x, r.bottom().max(frei) + 2.0);
                let schrift = FontId::proportional(13.0);
                let dunkel = self.auf_papier(Color32::from_rgb(150, 90, 0));
                maler.text(ort, Align2::CENTER_TOP, text, schrift, dunkel);
            } else if bild.geschlossen.contains(&t.id) {
                let strich = Stroke::new(1.5_f32, GRUEN);
                maler.rect_stroke(r, 4.0, strich, StrokeKind::Outside);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selbsthaltung_im_programm() {
        let mut app = ElektroCadApp::neu();
        let b = app.projekt.blatt_anlegen("Sim");
        app.blatt_wechseln(b);
        let baustein = modul_schrank::bausteine::bausteine().remove(0);
        app.einfuegen_beginnen(baustein.teil);
        app.einfuegen_klick(Punkt::mm(100, 100));
        app.neu_berechnen();
        app.mehr.simulation.offen = true;
        app.simulation_rechnen(0.0);
        let blatt = app.projekt.blatt(b).unwrap().clone();
        let schaltung = app.schaltung();
        // Ein-Taster = Taster mit Schließer
        let ein = blatt
            .bauteile
            .iter()
            .filter(|t| app.art_von(t) == SymbolArt::Schliesser)
            .find(|t| schaltung.bedienung(&t.kennzeichen) == Some(Bedienung::Taster))
            .unwrap()
            .kennzeichen
            .clone();
        app.mehr.simulation.umlegen(&ein, Bedienung::Taster);
        app.simulation_rechnen(0.0);
        assert!(!app.mehr.simulation.zustand.angezogen.is_empty());
        app.mehr.simulation.umlegen(&ein, Bedienung::Taster);
        app.simulation_rechnen(0.0);
        assert!(
            !app.mehr.simulation.zustand.angezogen.is_empty(),
            "hält sich selbst"
        );
        app.mehr.simulation.beenden();
        assert!(!app.simulation_an());
    }
}
