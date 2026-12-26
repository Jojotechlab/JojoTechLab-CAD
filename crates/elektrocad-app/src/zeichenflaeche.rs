//! Zeichenfläche (Mitte) (ausgelagert aus main.rs, unverändert).

use super::*;
use ecad_core::geraete::Leistenanfang;

impl ElektroCadApp {
    pub(crate) fn zeichenflaeche(&mut self, ui: &mut egui::Ui) {
        let (antwort, maler) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let flaeche = antwort.rect;
        let mitte = flaeche.center();
        let zu_bild = |a: &Ansicht, p: Punkt| {
            let b = a.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };

        if !self.eingepasst {
            self.alles_zeigen(flaeche);
            self.eingepasst = true;
            // Für Tests und Screenshots: Start-Ansicht "x_mm,y_mm,pixel_pro_mm"
            // ELEKTROCAD_MODUL=haus|schrank|platine, ELEKTROCAD_BLATT=Nummer
            let modul = match std::env::var("ELEKTROCAD_MODUL").as_deref() {
                Ok("haus") => Some(Modul::Haus),
                Ok("platine") => Some(Modul::Platine),
                Ok("schrank") => Some(Modul::Schaltschrank),
                _ => None,
            };
            if let Some(m) = modul.filter(|m| m.an(&self.programm.module)) {
                self.modul = m;
            }
            let nr = std::env::var("ELEKTROCAD_BLATT")
                .ok()
                .and_then(|t| t.parse::<usize>().ok());
            if let Some(id) = nr
                .and_then(|n| self.projekt.blaetter.get(n.wrapping_sub(1)))
                .map(|b| b.id)
            {
                self.blatt_wechseln(id);
            }
            if let Some(a) = std::env::var("ELEKTROCAD_ANSICHT")
                .ok()
                .and_then(|t| start_ansicht(&t))
            {
                self.ansicht = a;
            }
        }

        // Verschieben: mittlere oder rechte Maustaste ziehen.
        if antwort.dragged_by(egui::PointerButton::Middle)
            || antwort.dragged_by(egui::PointerButton::Secondary)
        {
            let d = antwort.drag_delta();
            self.ansicht.verschieben(d.x, d.y);
        }

        // Doppelklick auf das Schriftfeld: Blattvorlage öffnen
        if antwort.double_clicked()
            && self.werkzeug == "Auswahl"
            && !self.fb.an
            && let Some(maus) = antwort.interact_pointer_pos()
        {
            let p = self
                .ansicht
                .zu_welt(BildPunkt::neu(maus.x - mitte.x, maus.y - mitte.y));
            if Schriftfeld::bereich(&self.projekt.format_von(self.blatt)).enthaelt(p) {
                self.eigenschaften_offen = true;
            }
        }

        // Zoomen: Mausrad (und Zwei-Finger-Zoom am Touchpad) um den Mauszeiger.
        self.maus_welt = None;
        let mut roh = None;
        if let Some(maus) = antwort.hover_pos() {
            let um = BildPunkt::neu(maus.x - mitte.x, maus.y - mitte.y);
            let (rad, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let faktor = zoom as f64 * (1.0015_f64).powf(rad as f64);
            if (faktor - 1.0).abs() > 1e-6 {
                self.ansicht.zoomen(faktor, um);
            }
            roh = Some(self.ansicht.zu_welt(um));
            self.maus_welt = roh.map(|p| p.auf_raster(self.raster()));
        }
        // Formblatt-Ebene: der Plan ist verborgen, die Maus zeichnet am Formblatt
        if self.fb.an {
            self.fb_flaeche(&antwort, &maler, mitte, roh);
            return;
        }
        self.fang_suchen(roh);
        let start = ui.input(|i| i.pointer.press_origin()).map(|m| {
            self.ansicht
                .zu_welt(BildPunkt::neu(m.x - mitte.x, m.y - mitte.y))
        });
        if !self.skala_klick(&antwort) && !self.simulation_maus(&antwort) {
            self.maus_eingabe(&antwort, start);
        }
        if !self.simulation_an() {
            self.kontextmenue(&antwort);
        }

        // Farben wie auf Papier: weißes Blatt, schwarze Linien.
        let farben = ui.visuals();
        let hintergrund = farben.extreme_bg_color;
        let papier_farbe = self.papier_farbe();
        let tinte = self.linien_farbe();
        let raster_farbe = {
            let [r, g, b] = self.programm.aussehen.raster;
            Color32::from_rgb(r, g, b)
        };
        let linie = Stroke::new(1.6_f32, tinte);
        let bauteil = Stroke::new(1.4_f32, tinte);
        let text_farbe = tinte;
        maler.rect_filled(flaeche, 0.0, hintergrund);

        let format = self.projekt.format_von(self.blatt);
        let rechteck = |a: &Ansicht, r: ecad_core::Rechteck| {
            Rect::from_min_max(zu_bild(a, r.min), zu_bild(a, r.max))
        };
        maler.rect_filled(rechteck(&self.ansicht, format.papier()), 0.0, papier_farbe);

        // Raster: nur im sichtbaren Teil des Zeichenbereichs.
        let (lo, hi) = self.ansicht.sichtbar(flaeche.width(), flaeche.height());
        let bereich = format.zeichenbereich();
        let r = self.ansicht.anzeige_raster(self.raster());
        let (rlo, rhi) = (
            Punkt::neu(lo.x.max(bereich.min.x), lo.y.max(bereich.min.y)),
            Punkt::neu(hi.x.min(bereich.max.x), hi.y.min(bereich.max.y)),
        );
        let (x0, x1) = (rlo.x.0.div_euclid(r.0) + 1, rhi.x.0.div_euclid(r.0));
        let (y0, y1) = (rlo.y.0.div_euclid(r.0) + 1, rhi.y.0.div_euclid(r.0));
        if x1 >= x0 && y1 >= y0 && (x1 - x0 + 1) * (y1 - y0 + 1) <= RASTER_MAX_PUNKTE {
            for ix in x0..=x1 {
                for iy in y0..=y1 {
                    let p = zu_bild(
                        &self.ansicht,
                        Punkt::neu(Laenge(ix * r.0), Laenge(iy * r.0)),
                    );
                    maler.circle_filled(p, 0.8, raster_farbe);
                }
            }
        }

        self.formblatt_zeichnen(&maler, mitte);
        self.gitter_zeichnen(&maler, mitte);

        let sichtbar = |a: Punkt, b: Punkt| {
            a.x.max(b.x) >= lo.x
                && a.x.min(b.x) <= hi.x
                && a.y.max(b.y) >= lo.y
                && a.y.min(b.y) <= hi.y
        };

        let verborgen = self.verborgen();
        let Some(blatt) = self.projekt.blatt(self.blatt) else {
            return;
        };

        // Potenzialschienen: farbige Linie, Name links und rechts
        let schiene_dick = self.ansicht.pixel(Laenge::mm_f(0.5)).clamp(1.5, 6.0);
        for schiene in blatt.schienen.iter().filter(|s| !verborgen.ist(s.id)) {
            let (a, b) = schiene.strecke();
            if !sichtbar(a, b) {
                continue;
            }
            let farbe = self.potenzial_farbe(&schiene.potenzial);
            maler.line_segment(
                [zu_bild(&self.ansicht, a), zu_bild(&self.ansicht, b)],
                Stroke::new(schiene_dick, farbe),
            );
            let verweis = self.verweise.iter().find(|v| v.schiene == schiene.id);
            for t in ecad_core::blattbild::schienen_texte(blatt, schiene, verweis) {
                self.text(
                    &maler,
                    mitte,
                    t.position,
                    malen::ausrichtung(t.waagerecht, t.senkrecht),
                    &t.text,
                    t.hoehe(),
                    if t.ist_name { farbe } else { tinte },
                );
            }
        }

        // Verbindungspunkte: Leitungsende auf einer Schiene (T-Abzweig)
        let punkt_r = self.ansicht.pixel(Laenge::mm_f(0.8)).clamp(2.0, 8.0);
        for leitung in blatt.leitungen.iter().filter(|l| !verborgen.ist(l.id)) {
            for ende in leitung.enden() {
                if let Some(s) = blatt.schienen.iter().find(|s| {
                    let (a, b) = s.strecke();
                    ecad_core::geometrie::auf_strecke(ende, a, b)
                }) {
                    maler.circle_filled(
                        zu_bild(&self.ansicht, ende),
                        punkt_r,
                        self.potenzial_farbe(&s.potenzial),
                    );
                }
            }
        }

        // Räume (Grundriss): hell gefüllt, dicke Wände, Name + Fläche
        let massstab = blatt.massstab.unwrap_or(1);
        let wand = Stroke::new(
            self.ansicht.pixel(Laenge::mm_f(0.8)).max(2.0),
            Color32::from_gray(70),
        );
        for raum in &blatt.raeume {
            let r = Rect::from_min_max(
                zu_bild(&self.ansicht, raum.min),
                zu_bild(&self.ansicht, raum.max),
            );
            maler.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(240, 232, 215, 255));
            maler.rect_stroke(r, 0.0, wand, StrokeKind::Middle);
            let titel = format!(
                "{}  {} m²",
                raum.name,
                ecad_core::grundriss::zahl(raum.flaeche_m2(massstab), 1)
            );
            self.text(
                &maler,
                mitte,
                raum.min + Punkt::mm_f(2.0, 3.0),
                Align2::LEFT_CENTER,
                &titel,
                2.5,
                self.auf_papier(Color32::from_gray(90)),
            );
        }
        // Raum-Werkzeug: Vorschau
        if let (Some(a), Some(m)) = (self.raum_start, self.maus_welt) {
            let r = Rect::from_two_pos(zu_bild(&self.ansicht, a), zu_bild(&self.ansicht, m));
            maler.rect_stroke(
                r,
                0.0,
                Stroke::new(2.0_f32, Color32::from_rgb(60, 130, 230)),
                StrokeKind::Middle,
            );
        }

        // Leitungen (nur sichtbare Strecken), übereinanderliegende nur einmal
        let strecken: Vec<(Punkt, Punkt)> = blatt
            .leitungen
            .iter()
            .filter(|l| !verborgen.ist(l.id))
            .flat_map(|l| l.strecken())
            .filter(|(a, b)| sichtbar(*a, *b))
            .collect();
        malen::strecken_malen(&maler, &strecken, &|p| zu_bild(&self.ansicht, p), linie);
        let alles = verborgen.ids.is_empty();
        for p in &self.verbindungspunkte {
            // Punkt nur, wenn seine Leitung zu sehen ist
            let an = |(a, b): &(Punkt, Punkt)| ecad_core::geometrie::auf_strecke(*p, *a, *b);
            if !alles && !strecken.iter().any(an) {
                continue;
            }
            maler.circle_filled(zu_bild(&self.ansicht, *p), punkt_r, tinte);
        }
        // Warnung bleibt immer sichtbar, auch bei ausgeblendeten Ebenen
        self.ueberlappungen_zeichnen(&maler, mitte);
        // Leitungsdaten (Nummer, Farbe, Querschnitt) an der längsten Strecke
        let beschriftet = |l: &&ecad_core::Leitung| !verborgen.beschriftung && !verborgen.ist(l.id);
        for leitung in blatt.leitungen.iter().filter(beschriftet) {
            let teile: Vec<&str> = [&leitung.nummer, &leitung.farbe, &leitung.querschnitt]
                .into_iter()
                .map(String::as_str)
                .filter(|t| !t.is_empty())
                .collect();
            if teile.is_empty() {
                continue;
            }
            let Some((a, b)) = leitung
                .strecken()
                .max_by_key(|(a, b)| (a.x.0 - b.x.0).abs() + (a.y.0 - b.y.0).abs())
            else {
                continue;
            };
            if !sichtbar(a, b) {
                continue;
            }
            let m = Punkt::neu(Laenge((a.x.0 + b.x.0) / 2), Laenge((a.y.0 + b.y.0) / 2));
            // Senkrecht: Text rechts daneben, waagerecht: darüber
            let (p, ausrichtung) = if a.x == b.x {
                (m + Punkt::mm_f(0.8, 0.0), Align2::LEFT_CENTER)
            } else {
                (m - Punkt::mm_f(0.0, 0.8), Align2::CENTER_BOTTOM)
            };
            self.text(
                &maler,
                mitte,
                p,
                ausrichtung,
                &teile.join(" "),
                1.8,
                self.auf_papier(Color32::from_gray(90)),
            );
        }

        // Bauteile: Symbol-Grafik (eigene Grundsymbole), sonst Ersatz-Kasten.
        let kasten = self.ansicht.pixel(Laenge::mm(3));
        let strich = Stroke::new(
            self.ansicht.pixel(Laenge::mm_f(0.35)).clamp(1.0, 4.0),
            tinte,
        );
        let anfang = Leistenanfang::neu(blatt);
        for teil in blatt.bauteile.iter().filter(|t| !verborgen.ist(t.id)) {
            let Some(symbol) = self.projekt.symbole.get(&teil.symbol) else {
                continue;
            };
            let pos = teil.lage.position;
            let rand = Punkt::mm(15, 15);
            if !sichtbar(pos - rand, pos + rand) {
                continue;
            }
            let m = zu_bild(&self.ansicht, pos);
            // rechter Rand des Symbols: dort steht das Kennzeichen
            let mut rechts = pos.x + Laenge::mm(3);
            if symbol.grafik.is_empty() {
                for pin in &symbol.pins {
                    let p = zu_bild(&self.ansicht, teil.lage.anwenden(pin.position));
                    maler.line_segment([m, p], bauteil);
                    maler.circle_filled(p, 2.5, bauteil.color);
                }
                let r = Rect::from_center_size(m, Vec2::splat(2.0 * kasten));
                maler.rect_filled(r, 2.0, papier_farbe);
                maler.rect_stroke(r, 2.0, bauteil, StrokeKind::Middle);
            } else {
                for form in &symbol.grafik {
                    let form = form.platzieren(&teil.lage);
                    rechts = rechts.max(form.grenzen().1.x);
                    self.form_zeichnen(&maler, mitte, &form, strich, papier_farbe);
                }
                // Anschlussnummern (13/14, A1/A2 …) neben den Pins, nicht bei Klemmen
                // Haus-Symbole (einpolig) ohne Nummern: wirkt sonst unruhig
                let haus = modul_haus::ohne_anschlussnummern(&teil.symbol);
                if symbol.art != SymbolArt::Klemme && !haus {
                    for pin in &symbol.pins {
                        let innen = if pin.position.y.0 < 0 { 1.75 } else { -1.75 };
                        // Pin-Name (wenn eingeschaltet) rechts neben dem Pin
                        if pin.name_zeigen && !pin.name.is_empty() {
                            let q = Punkt::neu(
                                pin.position.x + Laenge::mm_f(0.75),
                                pin.position.y + Laenge::mm_f(innen),
                            );
                            self.text(
                                &maler,
                                mitte,
                                teil.lage.anwenden(q),
                                Align2::LEFT_CENTER,
                                &pin.name,
                                1.8,
                                text_farbe,
                            );
                        }
                        if pin.nummer_aus {
                            continue;
                        }
                        let p = Punkt::neu(
                            pin.position.x - Laenge::mm_f(0.75),
                            pin.position.y + Laenge::mm_f(innen),
                        );
                        self.text(
                            &maler,
                            mitte,
                            teil.lage.anwenden(p),
                            Align2::RIGHT_CENTER,
                            teil.pin_nummer(pin),
                            1.8,
                            text_farbe,
                        );
                    }
                }
            }
            rechts = rechts + Laenge::mm_f(1.5);
            if symbol.art == SymbolArt::Klemme {
                // Klemme: rechts nur die Nummer, links einmal die Leiste (wie "-X1  1 2 3")
                let (leiste, nummer) = teil
                    .kennzeichen
                    .rsplit_once(':')
                    .unwrap_or((teil.kennzeichen.as_str(), ""));
                self.text(
                    &maler,
                    mitte,
                    Punkt::neu(rechts, pos.y),
                    Align2::LEFT_CENTER,
                    nummer,
                    2.0,
                    text_farbe,
                );
                if anfang.ist_anfang(leiste, pos) {
                    let links = Punkt::neu(pos.x - Laenge::mm_f(2.5), pos.y);
                    self.text(
                        &maler,
                        mitte,
                        links,
                        Align2::RIGHT_CENTER,
                        leiste,
                        2.5,
                        text_farbe,
                    );
                }
            } else {
                self.text(
                    &maler,
                    mitte,
                    Punkt::neu(rechts, pos.y),
                    Align2::LEFT_CENTER,
                    &teil.kennzeichen,
                    2.5,
                    text_farbe,
                );
            }
            // Unter dem Kennzeichen, Zeile für Zeile: Stromkreis, Kontaktspiegel
            // (Spule), Querverweis (Kontakt, Grundriss <-> Stromlaufplan)
            let mut zeile = i64::from(teil.stromkreis.is_some());
            let unter = |zeile: i64| {
                Punkt::neu(
                    rechts,
                    pos.y + Laenge::mm_f(2.0) + Laenge(Laenge::mm(3).0 * zeile),
                )
            };
            // Stromkreis (Hausinstallation) klein in Blau unter dem Kennzeichen
            if let Some(k) = &teil.stromkreis {
                self.text(
                    &maler,
                    mitte,
                    unter(0) + Punkt::neu(Laenge(0), Laenge::mm_f(0.75)),
                    Align2::LEFT_CENTER,
                    k,
                    2.0,
                    self.auf_papier(Color32::from_rgb(30, 90, 200)),
                );
            }
            if verborgen.querverweise {
                continue;
            }
            if let Some(liste) = self.spiegel.get(&teil.id) {
                for k in liste {
                    let art = if k.art == SymbolArt::Oeffner {
                        "Ö"
                    } else {
                        "S"
                    };
                    self.text(
                        &maler,
                        mitte,
                        unter(zeile),
                        Align2::LEFT_TOP,
                        &format!("{art}  {}  {}", k.pins, k.verweis),
                        2.2,
                        text_farbe,
                    );
                    zeile += 1;
                }
            }
            if let Some(v) = self.querverweise.get(&teil.id) {
                self.text(
                    &maler,
                    mitte,
                    unter(zeile),
                    Align2::LEFT_TOP,
                    v,
                    2.2,
                    text_farbe,
                );
            }
        }

        if !verborgen.beschriftung {
            self.texte_zeichnen(&maler, mitte, tinte);
        }
        self.vergleich_zeichnen(&maler, mitte);
        self.simulation_zeichnen(&maler, mitte);
        self.markierung_zeichnen(&maler, mitte);
        self.skala_zeichnen(ui, &maler, flaeche);
        self.ebenen_hinweis(&maler, flaeche);
    }
}
