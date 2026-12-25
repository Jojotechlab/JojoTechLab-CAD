//! Bedienung der Zeichenfläche: Tasten (Esc, Pfeile, Entf …),
//! Fang an Anschlüssen (roter Kreis) und Rechtsklick-Menü.

use super::*;
use ecad_editor::fang::{self, Anschluss};

impl ElektroCadApp {
    /// Tasten zum Bearbeiten (nicht beim Schreiben und nicht über dem Symbol-Editor).
    pub(crate) fn tasten_bearbeiten(&mut self, ctx: &egui::Context) {
        // Maus über der Platinen-Fläche: dort gelten R, F und Pfeiltasten
        let platine = self.platinen.flaeche.maus_drauf;
        if ctx.wants_keyboard_input()
            || self.sym.aktiv
            || self.programm_fenster.frage.is_some()
            || platine
            || self.simulation_an()
        {
            return;
        }
        if self.fb.an {
            self.fb_tasten(ctx);
            return;
        }
        self.gruppe_tasten(ctx);
        let (esc, enter, entf, r, z, y) = ctx.input(|i| {
            let strg = i.modifiers.command;
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                i.key_pressed(egui::Key::R) && !strg,
                strg && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
                strg && (i.key_pressed(egui::Key::Y)
                    || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
            )
        });
        // Pfeiltasten: markiertes Bauteil einen Rasterschritt schieben
        let (dx, dy) = ctx.input(|i| {
            let mut d = (0, 0);
            if i.key_pressed(egui::Key::ArrowLeft) {
                d.0 -= 1;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                d.0 += 1;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                d.1 -= 1;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                d.1 += 1;
            }
            d
        });
        if esc {
            self.abbrechen();
        }
        if enter {
            self.leitung_fertig();
        }
        if entf {
            self.auswahl_loeschen();
        }
        if r {
            self.auswahl_drehen();
        }
        if z {
            self.rueckgaengig(false);
        }
        if y {
            self.rueckgaengig(true);
        }
        if dx != 0 || dy != 0 {
            self.auswahl_schieben(dx, dy);
        }
    }

    /// Esc: Leitung / Raum / Bauteil in der Hand verwerfen und zurück zur Auswahl.
    /// Ist schon "Auswahl" aktiv, wird nur die Markierung aufgehoben.
    pub(crate) fn abbrechen(&mut self) {
        // Beim Ziehen: Bauteil geht dahin zurück, wo es war
        if self.ziehen.take().is_some() {
            self.verschiebung = None;
            self.verlauf.rueckgaengig(&mut self.projekt);
            self.geaendert = true;
            return;
        }
        if self.mehr.gruppe_zug.is_some() {
            self.gruppe_leeren();
            self.rueckgaengig(false);
            return;
        }
        self.mehr.einfuegen = None;
        self.gruppe_leeren();
        self.leitung_punkte.clear();
        self.raum_start = None;
        if self.werkzeug == "Auswahl" {
            self.auswahl = None;
        }
        self.werkzeug = "Auswahl";
    }

    /// Markiertes Bauteil um (dx, dy) Rasterschritte schieben. Leitungen gehen mit.
    pub(crate) fn auswahl_schieben(&mut self, dx: i64, dy: i64) {
        let r = self.raster().0;
        let d = Punkt::neu(Laenge(dx * r), Laenge(dy * r));
        if self.gruppe_schritt(d) {
            return;
        }
        let Some(Treffer::Bauteil(id)) = self.auswahl else {
            return;
        };
        let Some(t) = self.projekt.bauteil_nach_id(id) else {
            return;
        };
        let ziel = t.lage.position + d;
        self.verlauf.merken(&self.projekt);
        self.bauteil_schieben(id, ziel);
    }

    /// Ein Schritt beim Verschieben (Maus oder Pfeiltasten).
    pub(crate) fn bauteil_schieben(&mut self, id: Id, ziel: Punkt) {
        let mut v = match self.verschiebung.take() {
            Some(v) if v.bauteil() == id => v,
            _ => match self.projekt.verschiebung(id) {
                Ok(v) => v,
                Err(_) => return,
            },
        };
        let vorher = v.weggefallen();
        if self.projekt.bauteil_ziehen(&mut v, ziel).is_ok() {
            self.geaendert = true;
        }
        if v.weggefallen() > vorher {
            self.datei.meldung =
                Some("Anschlüsse berühren sich direkt: Leitung dazwischen entfällt.".into());
        }
        if v.weggefallen() < vorher {
            // Weitergeschoben: Leitung ist wieder da
            self.datei.meldung = None;
        }
        self.verschiebung = Some(v);
    }

    /// Fang-Radius: mindestens 1,5 mm, am Bildschirm mindestens 10 Pixel.
    fn fang_radius(&self) -> Laenge {
        let pixel_pro_mm = self.ansicht.pixel(Laenge::mm(1)).max(0.01) as f64;
        Laenge::mm_f((10.0 / pixel_pro_mm).clamp(1.5, 4.0))
    }

    /// Anschluss unter der Maus suchen (nur bei Auswahl und Leitung).
    /// `roh` = Mausposition ohne Raster.
    pub(crate) fn fang_suchen(&mut self, roh: Option<Punkt>) {
        self.fang = None;
        let Some(roh) = roh else {
            return;
        };
        if self.werkzeug != "Auswahl" && self.werkzeug != "Leitung" {
            return;
        }
        self.fang = fang::anschluss_fang(&self.projekt, self.blatt, roh, self.fang_radius());
        // Die Maus springt genau auf den Anschluss
        if let Some(a) = self.fang {
            self.maus_welt = Some(a.punkt());
        }
    }

    /// Klick mit dem Leitung-Werkzeug. Liegt der Klick auf einem Anschluss,
    /// geht die Leitung genau dorthin (mit Knick). Auf einem Pin endet sie dann.
    pub(crate) fn leitung_klick(&mut self, p: Punkt) {
        match (self.leitung_punkte.last().copied(), self.fang) {
            (None, _) => self.leitung_punkte.push(p),
            (Some(letzter), Some(a)) => {
                self.leitung_punkte
                    .extend(fang::weg_zum_ziel(letzter, a.punkt()));
                if matches!(a, Anschluss::Pin(_)) && self.leitung_punkte.len() >= 2 {
                    self.leitung_fertig();
                }
            }
            (Some(letzter), None) => {
                let q = rechtwinklig(letzter, p);
                if q != letzter {
                    self.leitung_punkte.push(q);
                }
            }
        }
    }

    /// Vorschau der nächsten Strecke (Gummiband) bis zur Maus.
    pub(crate) fn gummiband(&self, letzter: Punkt, maus: Punkt) -> Vec<Punkt> {
        match self.fang {
            Some(a) => fang::weg_zum_ziel(letzter, a.punkt()),
            None => vec![rechtwinklig(letzter, maus)],
        }
    }

    /// Kleiner roter Kreis am gefangenen Anschluss.
    pub(crate) fn fang_zeichnen(&self, maler: &egui::Painter, mitte: Pos2) {
        let Some(a) = self.fang else {
            return;
        };
        let b = self.ansicht.zu_bild(a.punkt());
        let q = Pos2::new(mitte.x + b.x, mitte.y + b.y);
        let rot = Color32::from_rgb(220, 30, 30);
        maler.circle_stroke(q, 5.0, Stroke::new(1.8_f32, rot));
    }

    /// Rechtsklick auf die Zeichenfläche: Menü für Leitung, Bauteil oder Fläche.
    pub(crate) fn kontextmenue(&mut self, antwort: &egui::Response) {
        if antwort.secondary_clicked() {
            self.kontext_treffer = self.maus_welt.and_then(|p| self.treffer_bei(p));
        }
        antwort.context_menu(|ui| {
            match self.kontext_treffer {
                Some(t @ Treffer::Leitung(_)) => {
                    ui.strong("Leitung");
                    if ui.button("Leitung auswählen").clicked() {
                        self.auswahl_setzen(t);
                        ui.close();
                    }
                    if ui.button("Eigenschaften (Nummer, Farbe …)").clicked() {
                        self.auswahl_setzen(t);
                        self.eigenschaften_offen = true;
                        ui.close();
                    }
                    if ui.button("Leitung löschen").clicked() {
                        self.auswahl_setzen(t);
                        self.auswahl_loeschen();
                        ui.close();
                    }
                }
                Some(t @ Treffer::Bauteil(_)) => {
                    self.bauteil_info(ui, t);
                    ui.separator();
                    if ui.button("Bauteil auswählen").clicked() {
                        self.auswahl_setzen(t);
                        ui.close();
                    }
                    if ui.button("Drehen (R)").clicked() {
                        self.auswahl_setzen(t);
                        self.auswahl_drehen();
                        ui.close();
                    }
                    if let Treffer::Bauteil(id) = t
                        && self.zeigt(Funktion::SymbolEditor)
                        && ui.button("Symbol bearbeiten …").clicked()
                    {
                        let name = self.projekt.bauteil_nach_id(id).map(|b| b.symbol.clone());
                        if let Some(n) = name {
                            self.symbol_bearbeiten(&n);
                        }
                        ui.close();
                    }
                    if ui.button("Bauteil löschen").clicked() {
                        self.auswahl_setzen(t);
                        self.auswahl_loeschen();
                        ui.close();
                    }
                }
                Some(t @ Treffer::Raum(_)) => {
                    ui.strong("Raum");
                    if ui.button("Raum auswählen").clicked() {
                        self.auswahl_setzen(t);
                        ui.close();
                    }
                    if ui.button("Raum löschen").clicked() {
                        self.auswahl_setzen(t);
                        self.auswahl_loeschen();
                        ui.close();
                    }
                }
                Some(t @ Treffer::Text(_)) => {
                    ui.strong("Text");
                    if ui.button("Text ändern").clicked() {
                        self.auswahl_setzen(t);
                        self.eigenschaften_offen = true;
                        self.mehr.text_fokus = true;
                        ui.close();
                    }
                    if ui.button("Text löschen").clicked() {
                        self.auswahl_setzen(t);
                        self.auswahl_loeschen();
                        ui.close();
                    }
                }
                None => {}
            }
            if self.kontext_treffer.is_some() {
                ui.separator();
            }
            if ui.button("Werkzeug: Auswahl (Esc)").clicked() {
                self.abbrechen();
                ui.close();
            }
            if ui.button("Werkzeug: Leitung zeichnen").clicked() {
                self.werkzeug = "Leitung";
                ui.close();
            }
        });
    }

    /// Rechtsklick-Menü, oben: was ist das für ein Bauteil?
    fn bauteil_info(&self, ui: &mut egui::Ui, t: Treffer) {
        let Treffer::Bauteil(id) = t else { return };
        let Some(b) = self.projekt.bauteil_nach_id(id) else {
            return;
        };
        ui.strong(&b.kennzeichen);
        ui.weak(format!("Symbol: {}", b.symbol));
        match &b.artikel {
            Some(a) => {
                let teile = [&a.hersteller, &a.bezeichnung, &a.artikelnummer];
                let teile: Vec<&str> = teile.iter().map(|t| t.as_str()).collect();
                let text = teile.join(" ");
                ui.weak(format!("Artikel: {}", text.trim()));
            }
            None => drop(ui.weak("Artikel: –")),
        }
        let nr = self.projekt.blatt_nummer(self.blatt).unwrap_or(1);
        let feld = self
            .projekt
            .format_von(self.blatt)
            .feld_bei(b.lage.position);
        if let Some(f) = feld {
            ui.weak(format!("Ort: {}", seitenverweis(nr, f)));
        }
    }

    /// Vorhandenes Symbol im Symbol-Editor öffnen (zum Bearbeiten).
    /// Nach "Ins Projekt übernehmen" ändern sich alle Bauteile mit diesem Symbol.
    pub(crate) fn symbol_bearbeiten(&mut self, name: &str) {
        // Im Projekt, sonst aus "Meine Symbole"
        let symbol = self.projekt.symbole.get(name);
        if let Some(s) = symbol.or_else(|| self.meine.liste.get(name)) {
            self.sym.laden(s.clone());
            self.sym.offen = true;
            self.sym.meldung = Some(format!(
                "\"{name}\" geladen. Nach dem Ändern: Ins Projekt übernehmen"
            ));
        }
    }

    /// Wo liegen auf dem aktuellen Blatt zwei Leitungen übereinander?
    pub(crate) fn leitungs_ueberlappungen(&self) -> Vec<(Punkt, Punkt)> {
        let Some(b) = self.projekt.blatt(self.blatt) else {
            return Vec::new();
        };
        let gruppen: Vec<Vec<(Punkt, Punkt)>> =
            b.leitungen.iter().map(|l| l.strecken().collect()).collect();
        ecad_core::strecken::ueberlappungen(&gruppen)
    }

    /// Übereinanderliegende Leitungen rot (halb durchsichtig) markieren.
    pub(crate) fn ueberlappungen_zeichnen(&self, maler: &egui::Painter, mitte: Pos2) {
        let rot = Stroke::new(6.0_f32, Color32::from_rgba_unmultiplied(230, 30, 30, 110));
        for (a, b) in &self.ueberlappungen {
            let (a, b) = (self.ansicht.zu_bild(*a), self.ansicht.zu_bild(*b));
            maler.line_segment(
                [
                    Pos2::new(mitte.x + a.x, mitte.y + a.y),
                    Pos2::new(mitte.x + b.x, mitte.y + b.y),
                ],
                rot,
            );
        }
    }

    /// Objekt markieren, Werkzeug auf Auswahl stellen.
    fn auswahl_setzen(&mut self, t: Treffer) {
        self.gruppe_leeren();
        self.leitung_punkte.clear();
        self.werkzeug = "Auswahl";
        self.auswahl = Some(t);
        self.auswahl_geaendert();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// App mit leerem Blatt und einer Lampe bei (50|50) mm.
    fn app_mit_lampe() -> (ElektroCadApp, Id) {
        let mut app = ElektroCadApp::neu();
        let b = app.projekt.blatt_anlegen("Test");
        app.blatt = b;
        let id = app
            .projekt
            .bauteil_setzen(b, "lampe", "-E9", ecad_core::Lage::bei(Punkt::mm(50, 50)))
            .unwrap();
        (app, id)
    }

    #[test]
    fn symbol_bearbeiten_oeffnet_editor() {
        let (mut app, _) = app_mit_lampe();
        app.symbol_bearbeiten("lampe");
        assert!(app.sym.offen);
        assert_eq!(app.sym.symbol.name, "lampe");
    }

    #[test]
    fn doppelte_leitung_wird_gemeldet() {
        let (mut app, _) = app_mit_lampe();
        let b = app.blatt;
        app.projekt
            .leitung_ziehen(b, &[Punkt::mm(0, 0), Punkt::mm(20, 0)])
            .unwrap();
        assert!(app.leitungs_ueberlappungen().is_empty());
        app.projekt
            .leitung_ziehen(b, &[Punkt::mm(10, 0), Punkt::mm(30, 0)])
            .unwrap();
        assert_eq!(
            app.leitungs_ueberlappungen(),
            vec![(Punkt::mm(10, 0), Punkt::mm(20, 0))]
        );
    }

    #[test]
    fn esc_geht_zurueck_zur_auswahl() {
        let (mut app, _) = app_mit_lampe();
        app.werkzeug = "Leitung";
        app.leitung_punkte = vec![Punkt::mm(0, 0)];
        app.abbrechen();
        assert_eq!(app.werkzeug, "Auswahl");
        assert!(app.leitung_punkte.is_empty());
    }

    #[test]
    fn esc_beim_ziehen_setzt_zurueck() {
        let (mut app, id) = app_mit_lampe();
        let vorher = app.projekt.clone();
        // wie beim Beginn des Ziehens
        app.verlauf.merken(&app.projekt);
        app.ziehen = Some((id, Punkt::mm(0, 0)));
        app.auswahl = Some(Treffer::Bauteil(id));
        app.bauteil_schieben(id, Punkt::mm(80, 90));
        app.abbrechen();
        assert_eq!(app.projekt, vorher);
        assert_eq!(app.auswahl, Some(Treffer::Bauteil(id)));
    }

    #[test]
    fn klemmen_zaehlen_weiter() {
        let (mut app, _) = app_mit_lampe();
        app.projekt = ecad_core::Projekt::neu("x");
        app.blatt = app.projekt.blatt_anlegen("1");
        app.symbol_waehlen("klemme");
        assert_eq!(app.projekt.naechste_klemme(None), "-X1:1");
        for k in ["-X1:1", "-X1:2", "-X2:7"] {
            let lage = ecad_core::Lage::default();
            app.projekt
                .bauteil_setzen(app.blatt, "klemme", k, lage)
                .unwrap();
        }
        assert_eq!(app.projekt.naechste_klemme(None), "-X2:8");
        assert_eq!(app.projekt.naechste_klemme(Some("-X1")), "-X1:3");
    }

    #[test]
    fn pfeiltaste_schiebt_einen_rasterschritt() {
        let (mut app, id) = app_mit_lampe();
        app.auswahl = Some(Treffer::Bauteil(id));
        app.auswahl_schieben(1, 0);
        app.auswahl_schieben(0, -1);
        let pos = app.projekt.bauteil_nach_id(id).unwrap().lage.position;
        assert_eq!(
            pos,
            Punkt::mm(50, 50) + Punkt::neu(RASTER, Laenge(-RASTER.0))
        );
        // Rückgängig geht Schritt für Schritt
        app.rueckgaengig(false);
        let pos = app.projekt.bauteil_nach_id(id).unwrap().lage.position;
        assert_eq!(pos, Punkt::mm(50, 50) + Punkt::neu(RASTER, Laenge(0)));
    }

    #[test]
    fn leitung_rastet_am_pin_ein_und_endet_dort() {
        let (mut app, _) = app_mit_lampe();
        let pin = match fang::anschluesse(&app.projekt, app.blatt)[0] {
            Anschluss::Pin(p) => p,
            a => panic!("erwartet Pin, war {a:?}"),
        };
        app.werkzeug = "Leitung";
        // Start schräg neben dem Pin, ohne Fang
        let start = pin + Punkt::mm(-20, -10);
        app.fang_suchen(Some(start));
        app.leitung_klick(start);
        // Knapp neben den Pin klicken: Fang greift
        let nah = pin + Punkt::mm_f(0.7, 0.4);
        app.fang_suchen(Some(nah));
        assert_eq!(app.fang, Some(Anschluss::Pin(pin)));
        app.leitung_klick(nah);
        // Leitung ist fertig und endet genau auf dem Pin
        assert!(app.leitung_punkte.is_empty());
        let blatt = app.projekt.blatt(app.blatt).unwrap();
        let l = blatt.leitungen.last().unwrap();
        assert_eq!(*l.punkte.last().unwrap(), pin);
        assert_eq!(l.punkte[0], start);
    }
}
