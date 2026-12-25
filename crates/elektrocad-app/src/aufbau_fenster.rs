//! Fenster "Schrank-Aufbau": Montageplatte maßstäblich, Geräte auf Hutschienen
//! ziehen, automatisch platzieren, Belegung und Prüfung.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use ecad_core::Laenge;
use modul_schrank::aufbau;

/// Zustand des Fensters.
pub struct AufbauFenster {
    pub offen: bool,
    /// Gezeigte Platte (Index)
    pub platte: usize,
    /// Gewähltes Gerät (Kennzeichen)
    pub wahl: Option<String>,
    /// Beim Ziehen: Abstand Mauszeiger – linke obere Ecke in mm
    ziehen: Option<Vec2>,
    /// Gewählte Hutschiene oder gewählter Kanal
    pub(crate) teile: crate::aufbau_teile::TeileWahl,
    /// Maße für eine neue Platte in mm
    pub neu_breite: i64,
    pub neu_hoehe: i64,
    pub meldung: Option<String>,
}

impl AufbauFenster {
    pub fn neu() -> AufbauFenster {
        AufbauFenster {
            offen: std::env::var("ELEKTROCAD_AUFBAU").is_ok(),
            platte: 0,
            wahl: None,
            ziehen: None,
            teile: Default::default(),
            neu_breite: 600,
            neu_hoehe: 800,
            meldung: None,
        }
    }
}

/// Füllfarbe nach Kennbuchstabe: Q/F blau, K grün, X gelb, Rest weiß.
fn farbe(kennzeichen: &str) -> Color32 {
    match kennzeichen
        .trim_start_matches(['=', '+', '-'])
        .chars()
        .next()
    {
        Some('Q' | 'F') => Color32::from_rgb(200, 220, 245),
        Some('K') => Color32::from_rgb(205, 235, 205),
        Some('X') => Color32::from_rgb(245, 235, 180),
        _ => Color32::from_rgb(250, 250, 250),
    }
}

impl super::ElektroCadApp {
    pub(crate) fn aufbau_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.aufbau.offen;
        egui::Window::new("Schrank-Aufbau")
            .open(&mut offen)
            .default_width(1000.0)
            .show(ctx, |ui| self.aufbau_zeigen(ui));
        self.aufbau.offen = offen;
    }

    fn aufbau_zeigen(&mut self, ui: &mut egui::Ui) {
        if self.aufbau.platte >= self.projekt.platten.len() {
            self.aufbau.platte = 0;
        }
        self.aufbau_knoepfe(ui);
        if let Some(m) = &self.aufbau.meldung {
            ui.label(m);
        }
        if self.projekt.platten.is_empty() {
            ui.weak("Noch keine Montageplatte. Größe wählen und \"Neue Platte\" klicken.");
            return;
        }
        ui.horizontal_top(|ui| {
            self.aufbau_zeichnen(ui);
            ui.vertical(|ui| {
                ui.set_width(250.0);
                self.aufbau_seite(ui);
            });
        });
        ui.weak(
            "Maße = typische Werte, es gilt das Datenblatt. Aufbau, Abstände und Erwärmung \
             prüft eine Elektrofachkraft (DIN EN 61439).",
        );
    }

    fn aufbau_knoepfe(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let namen: Vec<String> = self
                .projekt
                .platten
                .iter()
                .map(|p| p.name.clone())
                .collect();
            if !namen.is_empty() {
                egui::ComboBox::from_id_salt("aufbau_platte")
                    .selected_text(&namen[self.aufbau.platte.min(namen.len() - 1)])
                    .show_ui(ui, |ui| {
                        for (i, n) in namen.iter().enumerate() {
                            ui.selectable_value(&mut self.aufbau.platte, i, n);
                        }
                    });
            }
            ui.add(
                egui::DragValue::new(&mut self.aufbau.neu_breite)
                    .range(200..=3000)
                    .suffix(" mm"),
            );
            ui.label("×");
            ui.add(
                egui::DragValue::new(&mut self.aufbau.neu_hoehe)
                    .range(300..=3000)
                    .suffix(" mm"),
            );
            if ui
                .button("Neue Platte")
                .on_hover_text("Mit Hutschienen und Kabelkanälen (Standard-Aufteilung)")
                .clicked()
            {
                self.verlauf.merken(&self.projekt);
                let name = format!("Platte {}", self.projekt.platten.len() + 1);
                let p =
                    aufbau::standard_platte(&name, self.aufbau.neu_breite, self.aufbau.neu_hoehe);
                self.projekt.platten.push(p);
                self.aufbau.platte = self.projekt.platten.len() - 1;
                self.geaendert = true;
            }
            if !namen.is_empty()
                && ui
                    .button("Automatisch platzieren")
                    .on_hover_text("Fehlende Geräte der Reihe nach auf die Schienen setzen")
                    .clicked()
            {
                self.verlauf.merken(&self.projekt);
                let (g, ohne) =
                    aufbau::automatisch_platzieren(&mut self.projekt, self.aufbau.platte);
                self.geaendert |= g > 0;
                self.aufbau.meldung = Some(if ohne > 0 {
                    format!("{g} Geräte gesetzt, {ohne} passen nicht mehr.")
                } else {
                    format!("{g} Geräte gesetzt.")
                });
            }
            if ui.button("Als CSV speichern").clicked() {
                self.aufbau.meldung = Some(self.csv_speichern("aufbau"));
            }
        });
    }

    /// Platte maßstäblich zeichnen; Geräte mit der Maus ziehen.
    fn aufbau_zeichnen(&mut self, ui: &mut egui::Ui) {
        let nr = self.aufbau.platte;
        let p = &self.projekt.platten[nr];
        let (b, h) = (p.breite.als_mm() as f32, p.hoehe.als_mm() as f32);
        let platz = Vec2::new((ui.available_width() - 260.0).max(300.0), 640.0);
        let (antwort, maler) = ui.allocate_painter(platz, Sense::click_and_drag());
        let massstab = (platz.x / b).min(platz.y / h) * 0.97;
        let ursprung = antwort.rect.min + (platz - Vec2::new(b, h) * massstab) / 2.0;
        let zu = |x: f64, y: f64| ursprung + Vec2::new(x as f32, y as f32) * massstab;
        let rechteck = |r: (f64, f64, f64, f64)| Rect::from_min_max(zu(r.0, r.1), zu(r.2, r.3));
        let dunkel = Stroke::new(1.0_f32, Color32::from_gray(60));
        maler.rect_filled(
            Rect::from_min_max(zu(0.0, 0.0), zu(b as f64, h as f64)),
            0.0,
            Color32::from_gray(215),
        );
        maler.rect_stroke(
            Rect::from_min_max(zu(0.0, 0.0), zu(b as f64, h as f64)),
            0.0,
            dunkel,
            egui::StrokeKind::Inside,
        );
        for k in &p.kanaele {
            let r = rechteck(k.rechteck_mm());
            maler.rect_filled(r, 0.0, Color32::from_gray(160));
            maler.rect_stroke(r, 0.0, dunkel, egui::StrokeKind::Inside);
        }
        for s in &p.schienen {
            let r = rechteck(s.rechteck_mm());
            maler.rect_filled(r, 0.0, Color32::from_gray(190));
            maler.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0_f32, Color32::from_gray(120)),
                egui::StrokeKind::Inside,
            );
        }
        let schrift = (3.2 * massstab).clamp(8.0, 14.0);
        let mut leisten_beschriftet = std::collections::BTreeSet::new();
        for e in &p.geraete {
            let r = rechteck(e.rechteck_mm());
            let gewaehlt = self.aufbau.wahl.as_deref() == Some(&e.kennzeichen);
            maler.rect_filled(r, 1.0, farbe(&e.kennzeichen));
            let rand = if gewaehlt {
                Stroke::new(2.5_f32, Color32::from_rgb(230, 120, 20))
            } else {
                dunkel
            };
            maler.rect_stroke(r, 1.0, rand, egui::StrokeKind::Inside);
            match e.kennzeichen.split_once(':') {
                // Klemme: Leiste einmal darüber, Nummer klein unten
                Some((leiste, nummer)) => {
                    if leisten_beschriftet.insert(leiste.to_string()) {
                        maler.text(
                            r.left_top() - Vec2::new(0.0, 2.0),
                            Align2::LEFT_BOTTOM,
                            leiste,
                            FontId::proportional(schrift),
                            Color32::BLACK,
                        );
                    }
                    maler.text(
                        r.center_bottom() - Vec2::new(0.0, 2.0),
                        Align2::CENTER_BOTTOM,
                        nummer,
                        FontId::proportional(schrift * 0.7),
                        Color32::BLACK,
                    );
                }
                None => {
                    maler.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        &e.kennzeichen,
                        FontId::proportional(schrift),
                        Color32::BLACK,
                    );
                }
            }
        }
        // Maus: Gerät unter dem Zeiger (oberstes zuerst)
        let mm = |pos: Pos2| ((pos - ursprung) / massstab).to_pos2();
        let treffer = |pos: Pos2| {
            let q = mm(pos);
            p.geraete.iter().rev().find(|e| {
                let (l, o, r, u) = e.rechteck_mm();
                (l..=r).contains(&(q.x as f64)) && (o..=u).contains(&(q.y as f64))
            })
        };
        self.aufbau_teil_markieren(&maler, &zu);
        // Wo wurde gedrückt? egui meldet ein Ziehen erst ein paar Pixel später
        let gedrueckt = antwort.ctx.input(|i| i.pointer.press_origin());
        let start = gedrueckt.or(antwort.interact_pointer_pos());
        let am_geraet = start.or(antwort.hover_pos()).and_then(treffer).is_some();
        if antwort.clicked()
            && let Some(pos) = antwort.interact_pointer_pos()
        {
            self.aufbau.wahl = treffer(pos).map(|e| e.kennzeichen.clone());
            self.aufbau.teile = Default::default();
        }
        if antwort.drag_started()
            && let Some(pos) = start
            && let Some(e) = treffer(pos)
        {
            self.aufbau.teile = Default::default();
            let ecke = Pos2::new(e.position.x.als_mm() as f32, e.position.y.als_mm() as f32);
            self.aufbau.ziehen = Some(mm(pos) - ecke);
            self.aufbau.wahl = Some(e.kennzeichen.clone());
            self.verlauf.merken(&self.projekt);
        }
        if let (Some(abstand), Some(k), Some(pos)) = (
            self.aufbau.ziehen,
            self.aufbau.wahl.clone(),
            antwort.interact_pointer_pos(),
        ) && antwort.dragged()
        {
            let ziel = mm(pos) - abstand;
            aufbau::verschieben(&mut self.projekt, nr, &k, ziel.x as f64, ziel.y as f64);
            self.geaendert = true;
        }
        if antwort.drag_stopped() {
            self.aufbau.ziehen = None;
        }
        if self.aufbau.ziehen.is_none()
            && !am_geraet
            && let Some(pos) = antwort.interact_pointer_pos().or(antwort.hover_pos())
        {
            let rand = (8.0 / massstab) as f64;
            self.aufbau_teile_maus(&antwort, mm(pos), mm(start.unwrap_or(pos)), rand);
        }
    }

    /// Rechts: gewähltes Gerät, Belegung, Befunde.
    fn aufbau_seite(&mut self, ui: &mut egui::Ui) {
        let nr = self.aufbau.platte;
        if let Some(k) = self.aufbau.wahl.clone()
            && let Some(e) = self.projekt.platten[nr]
                .geraete
                .iter_mut()
                .find(|e| e.kennzeichen == k)
        {
            ui.strong(&k);
            let mut bh = [e.breite.als_mm(), e.hoehe.als_mm()];
            let mut geaendert = false;
            ui.horizontal(|ui| {
                ui.label("Breite");
                geaendert |= ui
                    .add(
                        egui::DragValue::new(&mut bh[0])
                            .range(1.0..=1000.0)
                            .speed(0.5)
                            .suffix(" mm"),
                    )
                    .changed();
                ui.label("Höhe");
                geaendert |= ui
                    .add(
                        egui::DragValue::new(&mut bh[1])
                            .range(1.0..=1000.0)
                            .speed(0.5)
                            .suffix(" mm"),
                    )
                    .changed();
            });
            if geaendert {
                e.breite = Laenge::mm_f(bh[0]);
                e.hoehe = Laenge::mm_f(bh[1]);
                self.geaendert = true;
            }
            if ui.button("Von der Platte nehmen").clicked() {
                self.verlauf.merken(&self.projekt);
                aufbau::entfernen(&mut self.projekt, nr, &k);
                self.aufbau.wahl = None;
                self.geaendert = true;
            }
            ui.separator();
        } else {
            ui.weak("Gerät anklicken oder ziehen. Nahe einer Hutschiene rastet es ein.");
            ui.separator();
        }
        self.aufbau_teile_seite(ui);
        ui.strong("Belegung");
        for (i, (belegt, laenge)) in aufbau::belegung(&self.projekt.platten[nr])
            .into_iter()
            .enumerate()
        {
            let anteil = if laenge > 0.0 { belegt / laenge } else { 0.0 };
            ui.add(
                egui::ProgressBar::new(anteil as f32)
                    .text(format!("Schiene {}: {belegt:.0} / {laenge:.0} mm", i + 1)),
            );
        }
        ui.separator();
        ui.strong("Prüfung");
        let befunde = aufbau::pruefen(&self.projekt);
        if befunde.is_empty() {
            ui.label("Keine Befunde.");
        }
        for (warnung, t) in befunde {
            if warnung {
                ui.colored_label(ui.visuals().warn_fg_color, t);
            } else {
                ui.label(t);
            }
        }
    }
}
