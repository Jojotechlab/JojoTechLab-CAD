//! Formblatt zeichnen (unter dem Plan) und mit der Maus bearbeiten.

use std::hash::{DefaultHasher, Hash, Hasher};

use ecad_core::blattbild::{self, Element};
use ecad_core::formblatt::FormElement;
use ecad_editor::formblatt_editor as fe;

use super::formblatt_ebene::{FbWerkzeug, Zug};
use super::*;

const BLAU: Color32 = Color32::from_rgb(30, 110, 230);

impl ElektroCadApp {
    /// Ein fertiges Zeichenelement (mm, wie im PDF) auf die Fläche malen.
    fn element_zeichnen(&self, maler: &egui::Painter, mitte: Pos2, e: &Element) {
        let welt = |p: (f64, f64)| Punkt::mm_f(p.0, p.1);
        let zu_bild = |p: (f64, f64)| {
            let b = self.ansicht.zu_bild(welt(p));
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        let pixel = |mm: f64| self.ansicht.pixel(Laenge::mm_f(mm));
        let farbe = |f: blattbild::Rgb| self.auf_papier(Color32::from_rgb(f.0, f.1, f.2));
        // Dünne Linien bleiben auch beim Herauszoomen sichtbar
        let strich = |mm: f64, f| Stroke::new(pixel(mm).max(0.8), farbe(f));
        match e {
            Element::Linie {
                punkte,
                breite,
                farbe: f,
                geschlossen,
                fuellung,
            } => {
                let pkt: Vec<Pos2> = punkte.iter().map(|p| zu_bild(*p)).collect();
                let s = strich(*breite, *f);
                maler.add(match (geschlossen, fuellung) {
                    (_, Some(g)) => egui::Shape::convex_polygon(pkt, farbe(*g), s),
                    (true, None) => egui::Shape::closed_line(pkt, s),
                    (false, None) => egui::Shape::line(pkt, s),
                });
            }
            Element::Kreis {
                mitte: m,
                radius,
                breite,
                farbe: f,
                fuellung,
            } => {
                let (m, r) = (zu_bild(*m), pixel(*radius));
                if let Some(g) = fuellung {
                    maler.circle_filled(m, r, farbe(*g));
                }
                if let Some(f) = f {
                    maler.circle_stroke(m, r, strich(*breite, *f));
                }
            }
            Element::Text {
                position,
                text,
                hoehe,
                farbe: f,
                waagerecht,
                senkrecht,
            } => self.text(
                maler,
                mitte,
                welt(*position),
                malen::ausrichtung(*waagerecht, *senkrecht),
                text,
                hoehe / 1.25, // `text` rechnet Texthöhe in Schriftgröße um
                farbe(*f),
            ),
            Element::Bild {
                position,
                breite,
                hoehe,
                png,
            } => {
                let ende = (position.0 + breite, position.1 + hoehe);
                let r = Rect::from_min_max(zu_bild(*position), zu_bild(ende));
                match self.textur(maler.ctx(), png) {
                    Some(id) => {
                        let ganz = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                        maler.image(id, r, ganz, Color32::WHITE);
                    }
                    None => {
                        maler.rect_filled(r, 0.0, Color32::from_gray(225));
                    }
                }
            }
        }
    }

    /// Textur zu einem Bild, beim ersten Mal entpackt.
    fn textur(&self, ctx: &egui::Context, png: &str) -> Option<egui::TextureId> {
        let mut h = DefaultHasher::new();
        png.hash(&mut h);
        let mut alle = self.fb.texturen.borrow_mut();
        let t = alle.entry(h.finish()).or_insert_with(|| {
            let p = ecad_io::bild::pixel(png)?;
            let groesse = [p.breite as usize, p.hoehe as usize];
            let bild = egui::ColorImage::from_rgba_unmultiplied(groesse, &p.rgba);
            Some(ctx.load_texture("formblatt-bild", bild, egui::TextureOptions::LINEAR))
        });
        t.as_ref().map(|t| t.id())
    }

    /// Formblatt unter dem Plan: Rahmen, Schriftfeld, Logo.
    pub(crate) fn formblatt_zeichnen(&self, maler: &egui::Painter, mitte: Pos2) {
        let f = self.projekt.formblatt_oder_rahmen(self.blatt);
        for e in blattbild::formblatt_elemente(&f, &self.kontext(), &self.projekt.variablen) {
            self.element_zeichnen(maler, mitte, &e);
        }
    }

    /// Zeichenfläche, solange die Formblatt-Ebene an ist. `roh` = Maus in Welt-Koordinaten.
    pub(crate) fn fb_flaeche(
        &mut self,
        antwort: &egui::Response,
        maler: &egui::Painter,
        mitte: Pos2,
        roh: Option<Punkt>,
    ) {
        self.maus_welt = roh.map(|p| self.fb_einrasten(p));
        let (gedrueckt, shift) = antwort
            .ctx
            .input(|i| (i.pointer.press_origin(), i.modifiers.shift));
        let start = gedrueckt.map(|m| {
            self.ansicht
                .zu_welt(BildPunkt::neu(m.x - mitte.x, m.y - mitte.y))
        });
        if let Some(p) = roh {
            self.fb_maus(antwort, p, start.unwrap_or(p), shift);
        }
        // Losgelassen (auch außerhalb der Fläche): Ziehen beenden
        if antwort.drag_stopped() {
            self.fb_losgelassen(shift);
        }
        self.fb_zeichnen(maler, mitte, antwort.rect, shift);
    }

    /// Wie nah man klicken muss: 6 Pixel.
    fn fb_toleranz(&self) -> Laenge {
        Laenge::mm_f(6.0 / self.ansicht.pixel(Laenge::mm(1)).max(0.01) as f64)
    }

    /// Mausposition mit Fang: Linien der Nachbarn gehen vor, sonst das Raster.
    fn fb_einrasten(&self, p: Punkt) -> Punkt {
        // Das gezogene Teil soll nicht an sich selbst hängen bleiben
        let selbst = match &self.fb.zug {
            Some(Zug::Griff(nr, ..)) => vec![*nr],
            _ => Vec::new(),
        };
        let f = self.projekt.formblatt_oder_rahmen(self.blatt);
        fe::einrasten(&f, &selbst, p, self.fb.fang.0, self.fb_einrast_weite())
    }

    /// Ab wann eine Linie anzieht: 6 Pixel, höchstens 2 mm.
    fn fb_einrast_weite(&self) -> Laenge {
        self.fb_toleranz().min(Laenge::mm(2))
    }

    fn fb_maus(&mut self, antwort: &egui::Response, roh: Punkt, start: Punkt, shift: bool) {
        let links = egui::PointerButton::Primary;
        let fang = self.fb.fang.0;
        let m = self.fb_einrasten(roh);
        if antwort.clicked_by(links) {
            match self.fb.werkzeug {
                FbWerkzeug::Auswahl => {
                    self.fb_markieren(roh, shift);
                    // Doppelklick auf Text: gleich schreiben
                    self.fb.text_fokus = antwort.double_clicked();
                }
                FbWerkzeug::Bogen => self.fb_bogen_klick(m),
                FbWerkzeug::Text => self.fb_text_setzen(roh.auf_raster(fang)),
                FbWerkzeug::Bild => self.fb_bild_setzen(m),
                _ => {}
            }
        }
        if antwort.drag_started_by(links) {
            self.fb.zug = match self.fb.werkzeug {
                FbWerkzeug::Auswahl => Some(self.fb_zug_beginnen(start, shift)),
                FbWerkzeug::Linie | FbWerkzeug::Rechteck | FbWerkzeug::Kreis => {
                    Some(Zug::Neu(self.fb_einrasten(start)))
                }
                _ => None,
            };
        }
        if !antwort.dragged_by(links) {
            return;
        }
        let blatt = self.blatt;
        let weite = self.fb_einrast_weite();
        match &mut self.fb.zug {
            Some(Zug::Schieben(von, schon, vorher)) => {
                let alt = vorher.formblatt_oder_rahmen(blatt);
                let ziel = fe::schiebe_weg(&alt, &self.fb.auswahl, roh - *von, fang, weite);
                let schritt = ziel - *schon;
                if schritt != Punkt::default()
                    && let Ok(f) = self.projekt.formblatt_mut(blatt)
                {
                    *schon = ziel;
                    fe::verschieben(f, &self.fb.auswahl, schritt);
                }
            }
            Some(Zug::Griff(nr, griff, _)) => {
                if let Ok(f) = self.projekt.formblatt_mut(blatt)
                    && let Some(e) = f.elemente.get_mut(*nr)
                {
                    fe::griff_ziehen(&mut e.form, *griff, m);
                }
            }
            _ => {}
        }
    }

    /// Element an der Stelle `p`.
    fn fb_element_bei(&self, p: Punkt) -> Option<usize> {
        let k = self.kontext();
        let f = self.projekt.formblatt_oder_rahmen(self.blatt);
        fe::element_bei(&f, p, self.fb_toleranz(), &self.fb_anzeige(&k))
    }

    /// Klick mit dem Werkzeug "Auswahl". Umschalt = dazu oder weg.
    fn fb_markieren(&mut self, p: Punkt, shift: bool) {
        let neu = self.fb_element_bei(p);
        let a = &mut self.fb.auswahl;
        match (neu, shift) {
            (Some(i), true) if a.contains(&i) => a.retain(|x| *x != i),
            (Some(i), true) => a.push(i),
            (Some(i), false) => *a = vec![i],
            (None, true) => {}
            (None, false) => a.clear(),
        }
    }

    /// Ziehen beginnt: Anfass-Punkt, markiertes Teil oder Auswahl-Rahmen.
    fn fb_zug_beginnen(&mut self, p: Punkt, shift: bool) -> Zug {
        let vorher = || Box::new(self.projekt.clone());
        if let [i] = self.fb.auswahl[..]
            && let Some(e) = self
                .projekt
                .formblatt_oder_rahmen(self.blatt)
                .elemente
                .get(i)
            && let Some(g) = fe::griffe(&e.form)
                .iter()
                .position(|g| fe::entfernung(*g, p) <= self.fb_toleranz())
        {
            return Zug::Griff(i, g, vorher());
        }
        match self.fb_element_bei(p) {
            Some(i) => {
                let zug = Zug::Schieben(p, Punkt::default(), vorher());
                if !self.fb.auswahl.contains(&i) {
                    self.fb_markieren(p, shift);
                }
                zug
            }
            None => Zug::Rahmen(p),
        }
    }

    fn fb_losgelassen(&mut self, shift: bool) {
        match self.fb.zug.take() {
            Some(Zug::Neu(a)) => {
                if let Some(form) = self.maus_welt.and_then(|m| self.fb_form(a, m, shift)) {
                    self.fb_neu(FormElement::neu(form));
                }
            }
            Some(Zug::Rahmen(a)) => {
                if let Some(m) = self.maus_welt {
                    let k = self.kontext();
                    let f = self.projekt.formblatt_oder_rahmen(self.blatt);
                    let neu = fe::im_rechteck(&f, a, m, &self.fb_anzeige(&k));
                    if !shift {
                        self.fb.auswahl.clear();
                    }
                    for i in neu {
                        if !self.fb.auswahl.contains(&i) {
                            self.fb.auswahl.push(i);
                        }
                    }
                }
            }
            Some(Zug::Schieben(_, _, vorher)) => self.fb_zug_merken(&vorher),
            Some(Zug::Griff(nr, _, vorher)) => {
                if *vorher != self.projekt
                    && let Ok(f) = self.projekt.formblatt_mut(self.blatt)
                    && let Some(e) = f.elemente.get_mut(nr)
                {
                    fe::aufraeumen(&mut e.form);
                }
                self.fb_zug_merken(&vorher);
            }
            None => {}
        }
    }

    /// Ziehen fertig: ein Rückgängig-Schritt, wenn sich etwas geändert hat.
    fn fb_zug_merken(&mut self, vorher: &Projekt) {
        if *vorher != self.projekt {
            self.verlauf.merken(vorher);
            self.geaendert = true;
        }
    }

    /// Form, die beim Ziehen von `a` nach `m` entsteht.
    fn fb_form(&self, a: Punkt, m: Punkt, shift: bool) -> Option<Form> {
        Some(match self.fb.werkzeug {
            FbWerkzeug::Linie => {
                let m = match shift {
                    true if (m.x.0 - a.x.0).abs() >= (m.y.0 - a.y.0).abs() => Punkt::neu(m.x, a.y),
                    true => Punkt::neu(a.x, m.y),
                    false => m,
                };
                Form::Linie { punkte: vec![a, m] }
            }
            FbWerkzeug::Rechteck => {
                let mut r = Form::Rechteck { a, b: m };
                fe::aufraeumen(&mut r);
                r
            }
            FbWerkzeug::Kreis => Form::Kreis {
                mitte: a,
                radius: fe::entfernung(a, m),
            },
            _ => return None,
        })
    }

    /// Bogen: Mitte, Anfang, Ende anklicken.
    fn fb_bogen_klick(&mut self, m: Punkt) {
        if self.fb.punkte.contains(&m) {
            return;
        }
        self.fb.punkte.push(m);
        if let [mitte, start, ende] = self.fb.punkte[..] {
            self.fb.punkte.clear();
            self.fb_neu(FormElement::neu(Form::Bogen { mitte, start, ende }));
        }
    }

    /// Papier, Fang-Punkte, Formblatt, Auswahl und Vorschau. Der Plan bleibt verborgen.
    fn fb_zeichnen(&self, maler: &egui::Painter, mitte: Pos2, flaeche: Rect, shift: bool) {
        let a = &self.ansicht;
        let zu_bild = |p: Punkt| {
            let b = a.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        maler.rect_filled(flaeche, 0.0, maler.ctx().style().visuals.extreme_bg_color);
        let papier = self.projekt.format_von(self.blatt).papier();
        let blatt = Rect::from_min_max(zu_bild(papier.min), zu_bild(papier.max));
        maler.rect_filled(blatt, 0.0, Color32::from_rgb(238, 245, 255));

        // Fang-Punkte, nur im sichtbaren Teil des Papiers
        let r = a.anzeige_raster(self.fb.fang.0);
        let (lo, hi) = a.sichtbar(flaeche.width(), flaeche.height());
        let von = |a: Laenge, b: Laenge| a.max(b).0.div_euclid(r.0) + 1;
        let bis = |a: Laenge, b: Laenge| (a.min(b).0 - 1).div_euclid(r.0);
        let (x0, x1) = (von(lo.x, papier.min.x), bis(hi.x, papier.max.x));
        let (y0, y1) = (von(lo.y, papier.min.y), bis(hi.y, papier.max.y));
        if (x1 - x0 + 1).max(0) * (y1 - y0 + 1).max(0) <= RASTER_MAX_PUNKTE {
            for ix in x0..=x1 {
                for iy in y0..=y1 {
                    let p = zu_bild(Punkt::neu(Laenge(ix * r.0), Laenge(iy * r.0)));
                    maler.circle_filled(p, 0.7, Color32::from_rgb(185, 200, 225));
                }
            }
        }

        let kontext = self.kontext();
        let anzeige = self.fb_anzeige(&kontext);
        let f = self.projekt.formblatt_oder_rahmen(self.blatt);
        let zeichnen = |e: &FormElement| {
            let mut e = e.clone();
            // Leere Variable: Name in Blaugrau statt nichts
            if let Form::Text { text, .. } = &mut e.form {
                let neu = anzeige(text);
                if neu == *text && text.contains('{') {
                    e.farbe = (110, 130, 170);
                }
                *text = neu;
            }
            if let Some(e) =
                blattbild::element(&e, &f.bilder, &Kontext::default(), &BTreeMap::new())
            {
                self.element_zeichnen(maler, mitte, &e);
            }
        };
        f.elemente.iter().for_each(zeichnen);

        // Auswahl: Rahmen um jedes Teil, Anfass-Punkte nur bei einem
        let strich = Stroke::new(1.5_f32, BLAU);
        for e in self.fb.auswahl.iter().filter_map(|i| f.elemente.get(*i)) {
            let (p, q) = fe::rahmen(e, &anzeige);
            let r = Rect::from_min_max(zu_bild(p), zu_bild(q)).expand(3.0);
            maler.rect_stroke(r, 1.0, strich, StrokeKind::Middle);
            if self.fb.auswahl.len() == 1 {
                for g in fe::griffe(&e.form) {
                    let g = Rect::from_center_size(zu_bild(g), Vec2::splat(8.0));
                    maler.rect_filled(g, 1.0, Color32::WHITE);
                    maler.rect_stroke(g, 1.0, strich, StrokeKind::Middle);
                }
            }
        }
        if let Some(m) = self.maus_welt {
            match self.fb.zug {
                Some(Zug::Neu(a)) => {
                    if let Some(f) = self.fb_form(a, m, shift) {
                        self.form_zeichnen(maler, mitte, &f, strich, Color32::TRANSPARENT);
                    }
                }
                Some(Zug::Rahmen(a)) => {
                    let r = Rect::from_two_pos(zu_bild(a), zu_bild(m));
                    maler.rect_filled(r, 0.0, BLAU.gamma_multiply(0.12));
                    maler.rect_stroke(r, 0.0, Stroke::new(1.0_f32, BLAU), StrokeKind::Middle);
                }
                _ => {}
            }
            let bogen = match self.fb.punkte[..] {
                [mitte] => Some(Form::Kreis {
                    mitte,
                    radius: fe::entfernung(mitte, m),
                }),
                [mitte, start] => Some(Form::Bogen {
                    mitte,
                    start,
                    ende: m,
                }),
                _ => None,
            };
            if let Some(f) = bogen {
                self.form_zeichnen(maler, mitte, &f, strich, Color32::TRANSPARENT);
            }
            if self.fb.werkzeug != FbWerkzeug::Auswahl {
                maler.circle_stroke(zu_bild(m), 4.0, strich);
            }
        }
    }
}
