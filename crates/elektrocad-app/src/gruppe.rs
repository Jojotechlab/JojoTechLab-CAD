//! Mehrere Teile gemeinsam: Rahmen aufziehen, ziehen, kopieren, einfügen, löschen.

use std::collections::BTreeSet;

use super::*;
use ecad_core::Teilplan;
use ecad_format::makro::Makro;

impl ElektroCadApp {
    /// Ids von Gruppe oder Einzel-Auswahl (Räume gehören nicht dazu).
    pub(crate) fn auswahl_ids(&self) -> BTreeSet<Id> {
        if !self.mehr.gruppe.is_empty() {
            return self.mehr.gruppe.clone();
        }
        match self.auswahl {
            Some(Treffer::Bauteil(id) | Treffer::Leitung(id) | Treffer::Text(id)) => {
                BTreeSet::from([id])
            }
            _ => BTreeSet::new(),
        }
    }

    pub(crate) fn gruppe_leeren(&mut self) {
        self.mehr.gruppe.clear();
        self.mehr.rahmen = None;
        self.mehr.gruppe_zug = None;
    }

    /// Maus beim Werkzeug "Auswahl". `true` = erledigt, die normale Auswahl ruht.
    pub(crate) fn gruppe_maus(
        &mut self,
        antwort: &egui::Response,
        start: Option<Punkt>,
        p: Punkt,
    ) -> bool {
        let links = egui::PointerButton::Primary;
        let (umschalt, strg) = antwort
            .ctx
            .input(|i| (i.modifiers.shift, i.modifiers.command));
        let gezogen = antwort.dragged_by(links);
        if let Some(a) = self.mehr.rahmen {
            if !gezogen {
                self.mehr.rahmen = None;
                self.rahmen_auswaehlen(a, p, umschalt);
            }
            return true;
        }
        if let Some((a, vorher)) = &self.mehr.gruppe_zug {
            if gezogen {
                let d = (p - *a).auf_raster(self.raster());
                let vorher = vorher.clone();
                self.gruppe_ziehen(&vorher, d);
            } else {
                self.mehr.gruppe_zug = None;
            }
            return true;
        }
        if antwort.clicked_by(links) {
            if umschalt || strg {
                let ids = self.auswahl_ids();
                self.mehr.gruppe = ids;
                if let Some(Treffer::Bauteil(id) | Treffer::Leitung(id) | Treffer::Text(id)) =
                    self.treffer_bei(p)
                    && !self.mehr.gruppe.remove(&id)
                {
                    self.mehr.gruppe.insert(id);
                }
                self.gruppe_als_auswahl();
                return true;
            }
            self.mehr.gruppe.clear();
            return false;
        }
        if antwort.drag_started_by(links) {
            let s = start.unwrap_or(p);
            let t = self.treffer_bei(s);
            let id = match t {
                Some(Treffer::Bauteil(id) | Treffer::Leitung(id) | Treffer::Text(id)) => Some(id),
                _ => None,
            };
            match (t, id) {
                (_, Some(id)) if self.mehr.gruppe.contains(&id) => self.zug_beginnen(s),
                (Some(Treffer::Text(id)), _) => {
                    self.mehr.gruppe.clear();
                    self.auswahl = t;
                    self.auswahl_geaendert();
                    self.mehr.gruppe.insert(id);
                    self.zug_beginnen(s);
                    self.mehr.gruppe.clear();
                }
                (None, _) => {
                    self.mehr.rahmen = Some(s);
                    if !umschalt {
                        self.auswahl = None;
                        self.mehr.gruppe.clear();
                    }
                }
                _ => {
                    self.mehr.gruppe.clear();
                    return false;
                }
            }
            return true;
        }
        false
    }

    fn zug_beginnen(&mut self, start: Punkt) {
        if let Some(b) = self.projekt.blatt(self.blatt).cloned() {
            self.verlauf.merken(&self.projekt);
            self.mehr.gruppe_zug = Some((start, b));
        }
    }

    /// Immer vom Stand vorher aus schieben: so bleiben Leitungen sauber.
    fn gruppe_ziehen(&mut self, vorher: &ecad_core::Blatt, d: Punkt) {
        let ids = self.auswahl_ids();
        let id = self.blatt;
        if let Some(b) = self.projekt.blaetter.iter_mut().find(|b| b.id == id) {
            b.clone_from(vorher);
            self.projekt.gruppe_schieben(id, &ids, d);
            self.geaendert = true;
        }
    }

    fn rahmen_auswaehlen(&mut self, a: Punkt, b: Punkt, dazu: bool) {
        let v = self.verborgen();
        let mut ids = self.projekt.im_rechteck(self.blatt, a, b);
        let blatt = self.projekt.blatt(self.blatt);
        let texte = blatt.map(|b| b.texte.as_slice()).unwrap_or_default();
        ids.retain(|id| !v.ist(*id) && !(v.beschriftung && texte.iter().any(|t| t.id == *id)));
        if !dazu {
            self.mehr.gruppe.clear();
        }
        self.mehr.gruppe.extend(ids);
        self.gruppe_als_auswahl();
    }

    /// Nur ein Teil in der Gruppe: wie ein Klick darauf (Eigenschaften rechts).
    fn gruppe_als_auswahl(&mut self) {
        self.auswahl = None;
        let schiene = |id: &Id| {
            let b = self.projekt.blatt(self.blatt);
            b.is_some_and(|b| b.schienen.iter().any(|s| s.id == *id))
        };
        // Eine Schiene allein bleibt eine Gruppe (hat keine eigene Auswahl)
        if self.mehr.gruppe.len() == 1
            && !self.mehr.gruppe.iter().any(schiene)
            && let Some(id) = self.mehr.gruppe.pop_first()
            && let Some(b) = self.projekt.blatt(self.blatt)
        {
            self.auswahl = Some(if b.bauteile.iter().any(|t| t.id == id) {
                Treffer::Bauteil(id)
            } else if b.texte.iter().any(|t| t.id == id) {
                Treffer::Text(id)
            } else {
                Treffer::Leitung(id)
            });
        }
        self.auswahl_geaendert();
    }

    /// Kopieren, Ausschneiden, Einfügen, alles markieren.
    pub(crate) fn gruppe_tasten(&mut self, ctx: &egui::Context) {
        let (mut kopieren, mut schneiden, mut text) = (false, false, None);
        let alles = ctx.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Copy => kopieren = true,
                    egui::Event::Cut => schneiden = true,
                    egui::Event::Paste(t) => text = Some(t.clone()),
                    _ => {}
                }
            }
            i.modifiers.command && i.key_pressed(egui::Key::A)
        });
        if kopieren || schneiden {
            self.kopieren(ctx, schneiden);
        }
        if schneiden {
            self.auswahl_loeschen();
        }
        if let Some(t) = text {
            match Makro::aus_text(&t) {
                Ok(m) => self.einfuegen_beginnen(m.teil),
                Err(_) => {
                    self.datei.meldung = Some("Zwischenablage: kein Stück Schaltplan.".into());
                }
            }
        }
        if alles && self.werkzeug == "Auswahl" {
            let f = self.projekt.format_von(self.blatt).papier();
            self.rahmen_auswaehlen(f.min, f.max, false);
        }
    }

    /// Auswahl als Teilplan.
    pub(crate) fn auswahl_teilplan(&self) -> Teilplan {
        self.projekt
            .teilplan(self.blatt, &self.auswahl_ids(), RASTER)
    }

    pub(crate) fn kopieren(&mut self, ctx: &egui::Context, ausgeschnitten: bool) {
        let mut teil = self.auswahl_teilplan();
        if teil.ist_leer() {
            return;
        }
        teil.ausgeschnitten = ausgeschnitten;
        let n = teil.bauteile.len() + teil.leitungen.len() + teil.texte.len() + teil.schienen.len();
        let m = Makro {
            name: String::new(),
            teil,
        };
        ctx.copy_text(m.als_text());
        self.datei.meldung = Some(format!("{n} Teile kopiert. Einfügen mit Strg+V."));
    }

    /// Teilschaltung an die Maus hängen. Der nächste Klick setzt sie ab.
    pub(crate) fn einfuegen_beginnen(&mut self, teil: Teilplan) {
        if teil.ist_leer() {
            return;
        }
        if self.fb.an {
            self.fb_schalten(false);
        }
        self.leitung_punkte.clear();
        self.gruppe_leeren();
        self.auswahl = None;
        self.mehr.einfuegen = Some(teil);
        self.werkzeug = "Einfügen";
    }

    /// Klick beim Werkzeug "Einfügen".
    pub(crate) fn einfuegen_klick(&mut self, p: Punkt) {
        let Some(teil) = self.mehr.einfuegen.take() else {
            self.werkzeug = "Auswahl";
            return;
        };
        let vorher = self.projekt.clone();
        match self
            .projekt
            .teilplan_einfuegen(self.blatt, &teil, p.auf_raster(RASTER))
        {
            Ok(ids) => {
                self.verlauf.merken(&vorher);
                self.mehr.gruppe = ids;
                self.gruppe_als_auswahl();
                self.geaendert = true;
                self.werkzeug = "Auswahl";
            }
            Err(e) => {
                self.datei.meldung = Some(format!("Einfügen geht nicht: {e}"));
                self.mehr.einfuegen = Some(teil);
            }
        }
    }

    /// Gruppe löschen. `false` = es gibt keine Gruppe.
    pub(crate) fn gruppe_loeschen(&mut self) -> bool {
        if self.mehr.gruppe.is_empty() {
            return false;
        }
        self.verlauf.merken(&self.projekt);
        let ids = std::mem::take(&mut self.mehr.gruppe);
        let n = self.projekt.gruppe_loeschen(&ids);
        self.datei.meldung = Some(format!("{n} Teile gelöscht. Zurück mit Strg+Z."));
        self.auswahl = None;
        self.geaendert = true;
        true
    }

    /// Pfeiltasten: Gruppe oder Text schieben. `false` = nicht zuständig.
    pub(crate) fn gruppe_schritt(&mut self, d: Punkt) -> bool {
        let text = matches!(self.auswahl, Some(Treffer::Text(_)));
        if self.mehr.gruppe.is_empty() && !text {
            return false;
        }
        self.verlauf.merken(&self.projekt);
        let ids = self.auswahl_ids();
        self.projekt.gruppe_schieben(self.blatt, &ids, d);
        self.geaendert = true;
        true
    }

    /// Rahmen, Markierung der Gruppe und Vorschau beim Einfügen.
    pub(crate) fn gruppe_zeichnen(&self, maler: &egui::Painter, mitte: Pos2) {
        let zu_bild = |p: Punkt| {
            let b = self.ansicht.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        let orange = Color32::from_rgb(230, 120, 20);
        let strich = Stroke::new(2.0_f32, orange);
        if let (Some(a), Some(p)) = (self.mehr.rahmen, self.maus_welt) {
            let r = Rect::from_two_pos(zu_bild(a), zu_bild(p));
            maler.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(60, 130, 230, 30));
            let blau = Stroke::new(1.5_f32, Color32::from_rgb(60, 130, 230));
            maler.rect_stroke(r, 0.0, blau, StrokeKind::Middle);
        }
        if let Some(b) = self.projekt.blatt(self.blatt)
            && !self.mehr.gruppe.is_empty()
        {
            let drin = |id: Id| self.mehr.gruppe.contains(&id);
            let kasten = |(a, b): (Punkt, Punkt)| {
                let r = Rect::from_min_max(zu_bild(a), zu_bild(b));
                maler.rect_stroke(r.expand(3.0), 2.0, strich, StrokeKind::Outside);
            };
            for t in b.bauteile.iter().filter(|t| drin(t.id)) {
                kasten(ecad_editor::auswahl::bauteil_grenzen(&self.projekt, t));
            }
            for t in b.texte.iter().filter(|t| drin(t.id)) {
                kasten(t.grenzen());
            }
            for s in b.schienen.iter().filter(|s| drin(s.id)) {
                let (a, z) = s.strecke();
                kasten((a, z));
            }
            for l in b.leitungen.iter().filter(|l| drin(l.id)) {
                let punkte = l.punkte.iter().map(|p| zu_bild(*p)).collect();
                maler.add(egui::Shape::line(punkte, strich));
            }
        }
        if let (Some(t), Some(p)) = (&self.mehr.einfuegen, self.maus_welt) {
            let grau = Stroke::new(1.5_f32, Color32::from_gray(140));
            let p = p.auf_raster(RASTER);
            for teil in &t.bauteile {
                let mut lage = teil.lage;
                lage.position = lage.position + p;
                for form in t
                    .symbole
                    .get(&teil.symbol)
                    .into_iter()
                    .flat_map(|s| &s.grafik)
                {
                    let form = form.platzieren(&lage);
                    self.form_zeichnen(maler, mitte, &form, grau, Color32::TRANSPARENT);
                }
            }
            for s in &t.schienen {
                let (a, z) = s.strecke();
                maler.line_segment([zu_bild(a + p), zu_bild(z + p)], grau);
            }
            for l in &t.leitungen {
                let punkte = l.punkte.iter().map(|q| zu_bild(*q + p)).collect();
                maler.add(egui::Shape::line(punkte, grau));
            }
        }
    }

    /// Markierte Teile als ein Symbol in den Symbol-Editor laden.
    pub(crate) fn symbol_aus_markierung(&mut self) {
        let t = self.auswahl_teilplan();
        let s = ecad_editor::symbol_vorlagen::aus_teilplan(&t, "mein_symbol");
        self.sym.laden(s);
        self.sym.offen = true;
        self.sym.meldung = Some("Name und Anschlussnummern prüfen, dann übernehmen.".into());
    }

    /// Rechte Leiste: Was kann man mit der Gruppe machen?
    pub(crate) fn gruppe_bearbeiten(&mut self, ui: &mut egui::Ui) {
        if self.mehr.gruppe.is_empty() {
            return;
        }
        ui.heading(format!("{} Teile markiert", self.mehr.gruppe.len()));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Kopieren (Strg+C)").clicked() {
                self.kopieren(ui.ctx(), false);
            }
            if ui.button("Verdoppeln").clicked() {
                let t = self.auswahl_teilplan();
                self.einfuegen_beginnen(t);
            }
            if ui.button("Löschen (Entf)").clicked() {
                self.gruppe_loeschen();
            }
            if self.zeigt(Funktion::SymbolEditor)
                && ui
                    .button("Symbol daraus …")
                    .on_hover_text("Offene Enden werden Anschlüsse. Der Plan bleibt, wie er ist.")
                    .clicked()
            {
                self.symbol_aus_markierung();
            }
        });
        ui.weak("Ziehen = verschieben, Umschalt+Klick = dazu oder weg.");
        ui.separator();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rahmen_kopieren_einfuegen_loeschen() {
        let mut app = ElektroCadApp::neu();
        let b = app.projekt.blatt_anlegen("Test");
        app.blatt_wechseln(b);
        for (i, k) in ["-E8", "-E9"].iter().enumerate() {
            let lage = ecad_core::Lage::bei(Punkt::mm(50 + 25 * i as i64, 50));
            app.projekt.bauteil_setzen(b, "lampe", *k, lage).unwrap();
        }
        app.rahmen_auswaehlen(Punkt::mm(10, 10), Punkt::mm(60, 60), false);
        assert!(app.mehr.gruppe.is_empty(), "ein Teil = normale Auswahl");
        assert!(matches!(app.auswahl, Some(Treffer::Bauteil(_))));
        app.rahmen_auswaehlen(Punkt::mm(10, 10), Punkt::mm(90, 60), false);
        assert_eq!(app.mehr.gruppe.len(), 2);
        let t = app.auswahl_teilplan();
        app.einfuegen_beginnen(t);
        assert_eq!(app.werkzeug, "Einfügen");
        app.einfuegen_klick(Punkt::mm(50, 100));
        assert_eq!(app.projekt.blatt(b).unwrap().bauteile.len(), 4);
        assert_eq!(app.werkzeug, "Auswahl");
        app.auswahl_loeschen();
        assert_eq!(app.projekt.blatt(b).unwrap().bauteile.len(), 2);
        app.rueckgaengig(false);
        app.rueckgaengig(false);
        assert_eq!(app.projekt.blatt(b).unwrap().bauteile.len(), 2);
    }
}
