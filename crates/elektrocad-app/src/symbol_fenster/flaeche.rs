//! Zeichenfläche des Symbol-Editors (ausgelagert aus symbol_fenster.rs, unverändert).

use super::*;

impl SymbolEditor {
    /// Zeichenfläche mit Raster, Symbol und Vorschau.
    pub(crate) fn flaeche(&mut self, ui: &mut egui::Ui) {
        let groesse = Vec2::new(560.0, 400.0);
        let (rect, antwort) = ui.allocate_exact_size(groesse, Sense::click_and_drag());
        if self.einpassen {
            self.ansicht_einpassen(groesse);
            self.einpassen = false;
        }

        // Ansicht: Mausrad = Zoom, mittlere/rechte Taste ziehen = Ansicht schieben
        if antwort.hovered() {
            let (rad, pinch, maus) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            let um = maus.map(|m| m - rect.center()).unwrap_or(Vec2::ZERO);
            let faktor = (rad / 200.0).exp() * pinch;
            if (faktor - 1.0).abs() > 1e-4 {
                self.zoomen(faktor, um);
            }
        }
        if antwort.dragged_by(egui::PointerButton::Middle)
            || antwort.dragged_by(egui::PointerButton::Secondary)
        {
            self.versatz += antwort.drag_delta();
        }

        let maler = ui.painter_at(rect);
        let mitte = rect.center() + self.versatz;
        let z = self.zoom;
        let zu_bild = |p: Punkt| {
            Pos2::new(
                mitte.x + p.x.als_mm() as f32 * z,
                mitte.y + p.y.als_mm() as f32 * z,
            )
        };
        let zu_welt =
            |b: Pos2| Punkt::mm_f(((b.x - mitte.x) / z) as f64, ((b.y - mitte.y) / z) as f64);
        maler.rect_filled(rect, 4.0, Color32::WHITE);

        // Gitter: Punkte im Fang-Abstand, bei kleinem Zoom gröber
        if self.gitter {
            let mut schritt = self.fang_mm as f32;
            while schritt * z < 7.0 {
                schritt *= 2.0;
            }
            let lo = zu_welt(rect.min);
            let ru = zu_welt(rect.max);
            let x0 = (lo.x.als_mm() as f32 / schritt).floor() as i64;
            let x1 = (ru.x.als_mm() as f32 / schritt).ceil() as i64;
            let y0 = (lo.y.als_mm() as f32 / schritt).floor() as i64;
            let y1 = (ru.y.als_mm() as f32 / schritt).ceil() as i64;
            for ix in x0..=x1 {
                for iy in y0..=y1 {
                    let (x, y) = (ix as f32 * schritt, iy as f32 * schritt);
                    // Punkte im Pin-Raster (2,5 mm) etwas dunkler
                    let pin_raster =
                        (x / 2.5).fract().abs() < 1e-3 && (y / 2.5).fract().abs() < 1e-3;
                    let grau = if pin_raster { 170 } else { 215 };
                    let p = zu_bild(Punkt::mm_f(x as f64, y as f64));
                    maler.circle_filled(p, 1.0, Color32::from_gray(grau));
                }
            }
        }
        let achse = Stroke::new(1.0_f32, Color32::from_rgb(200, 220, 255));
        maler.line_segment(
            [
                Pos2::new(rect.left(), mitte.y),
                Pos2::new(rect.right(), mitte.y),
            ],
            achse,
        );
        maler.line_segment(
            [
                Pos2::new(mitte.x, rect.top()),
                Pos2::new(mitte.x, rect.bottom()),
            ],
            achse,
        );

        let tinte = Color32::from_gray(20);
        let markiert = Color32::from_rgb(230, 120, 0);
        let strich = |farbe: Color32| Stroke::new(2.0_f32, farbe);
        // Linien und Rechtecke (nicht markiert) gesammelt malen:
        // doppelte Linien sehen sonst dick aus
        let mut strecken = Vec::new();
        for (i, f) in self.symbol.grafik.iter().enumerate() {
            let markiert_jetzt = self.auswahl.contains(&Element::Form(i));
            match f {
                Form::Linie { punkte } if !markiert_jetzt => {
                    strecken.extend(punkte.windows(2).map(|w| (w[0], w[1])));
                }
                Form::Rechteck { a, b } if !markiert_jetzt => {
                    let e = [*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y), *a];
                    strecken.extend(e.windows(2).map(|w| (w[0], w[1])));
                }
                _ => {
                    let farbe = if markiert_jetzt { markiert } else { tinte };
                    form_malen(&maler, f, &zu_bild, strich(farbe), z);
                }
            }
        }
        crate::malen::strecken_malen(&maler, &strecken, &zu_bild, strich(tinte));
        for (i, p) in self.symbol.pins.iter().enumerate() {
            let farbe = if self.auswahl.contains(&Element::Pin(i)) {
                markiert
            } else {
                Color32::from_rgb(210, 30, 30)
            };
            let b = zu_bild(p.position);
            maler.circle_filled(b, 4.0, farbe);
            // Ausgeblendete Nummer blass zeigen
            let nr_farbe = if p.nummer_aus {
                farbe.gamma_multiply(0.35)
            } else {
                farbe
            };
            let kurz = match p.art {
                PinArt::Passiv => "",
                PinArt::Eingang => " (E)",
                PinArt::Ausgang => " (A)",
                PinArt::Bidirektional => " (E/A)",
                PinArt::Versorgung => " (V)",
            };
            maler.text(
                b + Vec2::new(6.0, -6.0),
                Align2::LEFT_BOTTOM,
                format!("{}{kurz}", p.nummer),
                FontId::proportional(13.0),
                nr_farbe,
            );
            if p.name_zeigen && !p.name.is_empty() {
                maler.text(
                    b + Vec2::new(6.0, 6.0),
                    Align2::LEFT_TOP,
                    &p.name,
                    FontId::proportional(12.0),
                    Color32::from_rgb(40, 90, 170),
                );
            }
        }
        // Rahmen um die Auswahl
        if let Some((a, b)) = se::rahmen(&self.symbol, &self.auswahl) {
            maler.rect_stroke(
                Rect::from_two_pos(zu_bild(a), zu_bild(b)).expand(5.0),
                2.0,
                Stroke::new(1.0_f32, markiert),
                StrokeKind::Middle,
            );
        }

        // Maus: Fang und Vorschau
        let fang = self.fang();
        // Pin: am Linienende rastet der Pin ein (Linie wird verlängert), sonst Pin-Raster
        let pin_radius = Laenge::mm_f((8.0 / z as f64).max(1.5));
        let roh = antwort.hover_pos().map(zu_welt);
        let maus = roh.map(|r| {
            if self.werkzeug == SWerkzeug::Pin {
                se::pin_ziel(&self.symbol, r, pin_radius, self.pin_raster)
            } else {
                r.auf_raster(fang)
            }
        });
        let vorschau = Stroke::new(1.5_f32, Color32::from_rgb(60, 130, 230));
        if let Some(m) = maus {
            maler.circle_stroke(zu_bild(m), 5.0, Stroke::new(1.0_f32, markiert));
            match (self.werkzeug, self.punkte.as_slice()) {
                (SWerkzeug::Linie, [_, ..]) => {
                    let mut alle: Vec<Pos2> = self.punkte.iter().map(|p| zu_bild(*p)).collect();
                    alle.push(zu_bild(m));
                    maler.add(egui::Shape::line(alle, vorschau));
                }
                (SWerkzeug::Rechteck, [a]) => {
                    maler.rect_stroke(
                        Rect::from_two_pos(zu_bild(*a), zu_bild(m)),
                        0.0,
                        vorschau,
                        StrokeKind::Middle,
                    );
                }
                (SWerkzeug::Kreis, [c]) | (SWerkzeug::Bogen, [c]) => {
                    maler.circle_stroke(zu_bild(*c), zu_bild(*c).distance(zu_bild(m)), vorschau);
                }
                (SWerkzeug::Bogen, [c, a]) => {
                    let pkt = ecad_core::grafik::bogen_punkte(*c, *a, m);
                    maler.add(egui::Shape::line(
                        pkt.iter().map(|p| zu_bild(*p)).collect(),
                        vorschau,
                    ));
                    maler.line_segment(
                        [zu_bild(*c), zu_bild(m)],
                        Stroke::new(0.5_f32, vorschau.color),
                    );
                }
                _ => {}
            }
            // Koordinaten unten links
            maler.text(
                rect.left_bottom() + Vec2::new(6.0, -4.0),
                Align2::LEFT_BOTTOM,
                format!(
                    "x {}  y {}  mm   Zoom {:.0} %",
                    m.x.als_mm(),
                    m.y.als_mm(),
                    self.zoom / ZOOM_START * 100.0
                )
                .replace('.', ","),
                FontId::monospace(11.0),
                Color32::from_gray(120),
            );
        }

        // Ziehen mit der linken Maustaste (nur Werkzeug Auswahl)
        let shift = ui.input(|i| i.modifiers.shift);
        if self.werkzeug == SWerkzeug::Auswahl {
            if antwort.drag_started_by(egui::PointerButton::Primary)
                && let Some(start_bild) = ui.input(|i| i.pointer.press_origin())
            {
                let start = zu_welt(start_bild);
                match se::element_bei(&self.symbol, start, Laenge::mm_f(4.0 / z as f64 + 0.3)) {
                    Some(e) => {
                        if !self.auswahl.contains(&e) {
                            if !shift {
                                self.auswahl.clear();
                            }
                            self.auswahl.push(e);
                        }
                        self.ziehen = Some(Ziehen::Verschieben {
                            start,
                            vorher: self.symbol.clone(),
                        });
                    }
                    None => self.ziehen = Some(Ziehen::Rahmen { start }),
                }
            }
            let jetzt = antwort.interact_pointer_pos().map(zu_welt);
            match (&self.ziehen, jetzt) {
                (Some(Ziehen::Verschieben { start, vorher }), Some(j)) => {
                    let delta = (j - *start).auf_raster(fang);
                    let mut s = vorher.clone();
                    se::verschieben(&mut s, &self.auswahl, delta, self.pin_raster);
                    self.symbol = s;
                }
                (Some(Ziehen::Rahmen { start }), Some(j)) => {
                    let r = Rect::from_two_pos(zu_bild(*start), zu_bild(j));
                    maler.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(60, 130, 230, 25));
                    maler.rect_stroke(r, 0.0, vorschau, StrokeKind::Middle);
                }
                _ => {}
            }
            if antwort.drag_stopped() {
                match self.ziehen.take() {
                    Some(Ziehen::Verschieben { vorher, .. }) => {
                        if vorher != self.symbol {
                            self.verlauf.merken(&vorher);
                        }
                    }
                    Some(Ziehen::Rahmen { start }) => {
                        if let Some(j) = jetzt.or(maus) {
                            let neu = se::im_rechteck(&self.symbol, start, j);
                            if !shift {
                                self.auswahl.clear();
                            }
                            for e in neu {
                                if !self.auswahl.contains(&e) {
                                    self.auswahl.push(e);
                                }
                            }
                        }
                    }
                    None => {}
                }
            }
        }

        // Klicks
        if antwort.double_clicked() && self.werkzeug == SWerkzeug::Linie {
            self.linie_fertig();
        } else if antwort.clicked()
            && let Some(m) = maus
        {
            match self.werkzeug {
                SWerkzeug::Auswahl => {
                    let ort = zu_welt(antwort.interact_pointer_pos().unwrap_or(mitte));
                    let e = se::element_bei(&self.symbol, ort, Laenge::mm_f(4.0 / z as f64 + 0.3));
                    match (e, shift) {
                        // Umschalt+Klick: dazu nehmen / wieder abwählen
                        (Some(e), true) => {
                            if let Some(i) = self.auswahl.iter().position(|x| *x == e) {
                                self.auswahl.remove(i);
                            } else {
                                self.auswahl.push(e);
                            }
                        }
                        (Some(e), false) => self.auswahl = vec![e],
                        (None, false) => self.auswahl.clear(),
                        (None, true) => {}
                    }
                }
                SWerkzeug::Linie => {
                    if self.punkte.last() != Some(&m) {
                        self.punkte.push(m);
                    }
                }
                SWerkzeug::Rechteck => match self.punkte.first().copied() {
                    Some(a) if a != m => self.form_fertig(Form::Rechteck { a, b: m }),
                    Some(_) => {}
                    None => self.punkte.push(m),
                },
                SWerkzeug::Kreis => match self.punkte.first().copied() {
                    Some(c) if c != m => {
                        let dx = (m.x.0 - c.x.0) as f64;
                        let dy = (m.y.0 - c.y.0) as f64;
                        let r = Laenge((dx * dx + dy * dy).sqrt().round() as i64);
                        self.form_fertig(Form::Kreis {
                            mitte: c,
                            radius: r,
                        });
                    }
                    Some(_) => {}
                    None => self.punkte.push(m),
                },
                SWerkzeug::Bogen => match self.punkte.as_slice() {
                    [] => self.punkte.push(m),
                    [c] => {
                        if *c != m {
                            self.punkte.push(m);
                        }
                    }
                    [c, a] => {
                        if m != *c {
                            let (c, a) = (*c, *a);
                            self.form_fertig(Form::Bogen {
                                mitte: c,
                                start: a,
                                ende: m,
                            });
                        }
                    }
                    _ => self.punkte.clear(),
                },
                SWerkzeug::Text => {
                    if !self.text.trim().is_empty() {
                        let t = self.text.clone();
                        self.form_fertig(Form::Text {
                            position: m,
                            text: t,
                            hoehe: Laenge::mm_f(2.5),
                        });
                    }
                }
                SWerkzeug::Pin => {
                    let vorher = self.symbol.clone();
                    let r = roh.unwrap_or(m);
                    match se::pin_setzen_am_ende(&mut self.symbol, r, pin_radius, self.pin_raster) {
                        Some(_) => self.verlauf.merken(&vorher),
                        None => {
                            let nr = self
                                .symbol
                                .pins
                                .iter()
                                .find(|p| p.position == m)
                                .map(|p| p.nummer.clone())
                                .unwrap_or_default();
                            self.meldung = Some(format!(
                                "Dort ist schon Pin {nr}. Für engere Pins das Pin-Raster feiner stellen."
                            ));
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn linie_fertig(&mut self) {
        if self.punkte.len() >= 2 {
            let punkte = std::mem::take(&mut self.punkte);
            self.form_fertig(Form::Linie { punkte });
        } else {
            self.punkte.clear();
        }
    }
}

/// Eine Form im Editor malen. `zoom` = Pixel pro mm.
pub(crate) fn form_malen(
    maler: &egui::Painter,
    f: &Form,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    strich: Stroke,
    zoom: f32,
) {
    match f {
        Form::Linie { punkte } => {
            maler.add(egui::Shape::line(
                punkte.iter().map(|p| zu_bild(*p)).collect(),
                strich,
            ));
        }
        Form::Rechteck { a, b } => {
            maler.rect_stroke(
                Rect::from_two_pos(zu_bild(*a), zu_bild(*b)),
                0.0,
                strich,
                StrokeKind::Middle,
            );
        }
        Form::Kreis { mitte, radius } => {
            maler.circle_stroke(zu_bild(*mitte), radius.als_mm() as f32 * zoom, strich);
        }
        Form::Text {
            position,
            text,
            hoehe,
        } => {
            maler.text(
                zu_bild(*position),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(hoehe.als_mm() as f32 * zoom),
                strich.color,
            );
        }
        Form::Bogen { .. } => {
            maler.add(egui::Shape::line(
                f.umriss().iter().map(|p| zu_bild(*p)).collect(),
                strich,
            ));
        }
        Form::Flaeche { punkte } => {
            maler.add(egui::Shape::convex_polygon(
                punkte.iter().map(|p| zu_bild(*p)).collect(),
                strich.color,
                strich,
            ));
        }
        Form::Scheibe { mitte: c, radius } => {
            maler.circle_filled(zu_bild(*c), radius.als_mm() as f32 * zoom, strich.color);
        }
    }
}
