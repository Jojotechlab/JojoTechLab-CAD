//! Fenster "Pläne vergleichen": diesen Plan mit einer anderen Datei vergleichen.
//! Auf dem Blatt: grün = neu, orange = geändert. Weggefallenes steht rot in der Liste.

use super::*;
use ecad_core::vergleich::{Aenderung, Art as Was, vergleichen};

#[derive(Default)]
pub(crate) struct VergleichFenster {
    pub offen: bool,
    /// (Dateiname, alter Plan)
    alt: Option<(String, Projekt)>,
    liste: gemerkt::Gemerkt<Vec<Aenderung>>,
    meldung: Option<String>,
}

fn farbe(a: Was) -> Color32 {
    match a {
        Was::Neu => Color32::from_rgb(30, 160, 60),
        Was::Anders => Color32::from_rgb(225, 130, 0),
        Was::Weg => Color32::from_rgb(215, 50, 50),
    }
}

impl ElektroCadApp {
    pub(crate) fn vergleich_fenster(&mut self, ctx: &egui::Context) {
        if !self.mehr.vergleich.offen {
            return;
        }
        let mut offen = true;
        egui::Window::new("Pläne vergleichen")
            .open(&mut offen)
            .default_width(420.0)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| self.vergleich_zeigen(ui));
        self.mehr.vergleich.offen = offen;
    }

    fn vergleich_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Alte Datei wählen …").clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("JojoTechLab-CAD-Projekt", &["json", "sicherung"])
                    .set_title("Mit welchem Stand vergleichen?")
                    .pick_file()
            {
                self.vergleich_laden(&p);
            }
            if let Some((name, _)) = &self.mehr.vergleich.alt {
                ui.label(format!("Vergleich mit: {name}"));
            }
        });
        if let Some(m) = &self.mehr.vergleich.meldung {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
        let Some(liste) = self.vergleich_liste() else {
            ui.weak("Zeigt, was seit einem älteren Stand derselben Datei anders ist.");
            return;
        };
        ui.horizontal(|ui| {
            for (art, text) in [
                (Was::Neu, "neu"),
                (Was::Anders, "geändert"),
                (Was::Weg, "weg"),
            ] {
                let n = liste.iter().filter(|a| a.art == art).count();
                ui.colored_label(farbe(art), format!("{n} {text}"));
            }
        });
        ui.separator();
        let hoehe = ui.text_style_height(&egui::TextStyle::Body);
        let mut ziel = None;
        egui::ScrollArea::vertical().max_height(360.0).show_rows(
            ui,
            hoehe,
            liste.len(),
            |ui, zeilen| {
                for a in &liste[zeilen] {
                    let nr = a.blatt.and_then(|b| self.projekt.blatt_nummer(b));
                    let ort = nr.map_or("Projekt".into(), |n| format!("Blatt {n}"));
                    let text = egui::RichText::new(format!("{ort}: {}", a.text));
                    if ui.link(text.color(farbe(a.art))).clicked() {
                        ziel = a.blatt.map(|b| (b, a.objekt.unwrap_or(b)));
                    }
                }
            },
        );
        if let Some((b, o)) = ziel {
            self.zum_objekt(b, o);
        }
    }

    fn vergleich_laden(&mut self, pfad: &std::path::Path) {
        let v = &mut self.mehr.vergleich;
        v.liste = Default::default();
        match ecad_format::laden(pfad) {
            Ok(p) => {
                // Ids gelten nur innerhalb derselben Datei
                let gleich = p
                    .blaetter
                    .iter()
                    .any(|b| self.projekt.blatt(b.id).is_some());
                let anderer = p.name != self.projekt.name || !gleich;
                v.meldung = anderer.then(|| {
                    "Achtung: Das scheint ein anderes Projekt zu sein. \
                     Der Vergleich passt nur für zwei Stände derselben Datei."
                        .into()
                });
                v.alt = Some((datei::kurzname(pfad), p));
            }
            Err(e) => v.meldung = Some(format!("Nicht lesbar: {e}")),
        }
    }

    fn vergleich_liste(&mut self) -> Option<std::rc::Rc<Vec<Aenderung>>> {
        let nummer = self.plan_nummer();
        let v = &mut self.mehr.vergleich;
        let (_, alt) = v.alt.as_ref()?;
        Some(v.liste.holen(nummer, || vergleichen(alt, &self.projekt)))
    }

    /// Neue und geänderte Teile auf dem Blatt farbig umranden.
    pub(crate) fn vergleich_zeichnen(&mut self, maler: &egui::Painter, mitte: Pos2) {
        if !self.mehr.vergleich.offen {
            return;
        }
        let Some(liste) = self.vergleich_liste() else {
            return;
        };
        let zu_bild = |p: Punkt| {
            let b = self.ansicht.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        let Some(b) = self.projekt.blatt(self.blatt) else {
            return;
        };
        for a in liste.iter().filter(|a| a.blatt == Some(self.blatt)) {
            let strich = Stroke::new(3.0_f32, farbe(a.art).gamma_multiply(0.8));
            let Some(id) = a.objekt else { continue };
            let grenzen = if let Some(t) = b.bauteile.iter().find(|t| t.id == id) {
                ecad_editor::auswahl::bauteil_grenzen(&self.projekt, t)
            } else if let Some(t) = b.texte.iter().find(|t| t.id == id) {
                t.grenzen()
            } else if let Some(r) = b.raeume.iter().find(|r| r.id == id) {
                (r.min, r.max)
            } else {
                if let Some(l) = b.leitungen.iter().find(|l| l.id == id) {
                    let punkte = l.punkte.iter().map(|p| zu_bild(*p)).collect();
                    maler.add(egui::Shape::line(punkte, strich));
                }
                continue;
            };
            let r = Rect::from_min_max(zu_bild(grenzen.0), zu_bild(grenzen.1));
            maler.rect_stroke(r.expand(6.0), 3.0, strich, StrokeKind::Outside);
        }
    }
}
