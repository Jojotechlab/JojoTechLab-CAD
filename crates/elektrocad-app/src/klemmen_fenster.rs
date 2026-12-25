//! Fenster "Klemmenplan": Aufbau wie der Klemmenplan der IHK-Abschlussprüfung
//! (Elektroniker/-in für Betriebstechnik): ein Block je Reihenklemme mit den
//! Spalten Ziel | Funktion | Klemme | Brücke | Ziel. Eigene Zeichnung, nur
//! der Aufbau ist angelehnt.
//!
//! ```text
//!  ┌──────────────────────────────────────────────────────────┐
//!  │ Reihenklemme -X1                                          │
//!  ├────────────┬──────────────┬────────┬────────┬────────────┤
//!  │ Ziel       │ Funktion     │ Klemme │ Brücke │ Ziel       │
//!  ├────────────┼──────────────┼────────┼────────┼────────────┤
//!  │ -K1:2      │ Motor 3~ U1  │   1    │   ●    │ -M1:U1     │
//!  │ -K1:4      │ Motor 3~ V1  │   2    │   ●    │ -M1:V1     │
//!  └────────────┴──────────────┴────────┴────────┴────────────┘
//! ```

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use modul_schrank::klemmen::{Klemmenart, Leiste, klemmenplan_mit};

use crate::gemerkt::Gemerkt;

/// Zustand des Fensters.
#[derive(Default)]
pub struct KlemmenFenster {
    pub offen: bool,
    pub meldung: Option<String>,
    /// Angeklickte Klemme (Bauteil) zum Bearbeiten der Funktion
    pub wahl: Option<ecad_core::Id>,
    plan: Gemerkt<Vec<Leiste>>,
}

impl KlemmenFenster {
    pub fn neu() -> KlemmenFenster {
        KlemmenFenster {
            offen: std::env::var("ELEKTROCAD_KLEMMENPLAN").is_ok(),
            ..Default::default()
        }
    }
}

/// Spaltenbreiten in Pixel: Ziel, Funktion, Klemme, Brücke, Ziel.
const SPALTEN: [f32; 5] = [150.0, 150.0, 60.0, 56.0, 150.0];
const ZEILE: f32 = 22.0;
const KOEPFE: [&str; 5] = ["Ziel", "Funktion", "Klemme", "Brücke", "Ziel"];

impl super::ElektroCadApp {
    pub(crate) fn klemmen_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.klemmenplan.offen;
        egui::Window::new("Klemmenplan")
            .open(&mut offen)
            .default_width(SPALTEN.iter().sum::<f32>() + 40.0)
            .show(ctx, |ui| self.klemmenplan_zeigen(ui));
        self.klemmenplan.offen = offen;
    }

    fn klemmenplan_zeigen(&mut self, ui: &mut egui::Ui) {
        let nummer = self.plan_nummer();
        let plan = self.klemmenplan.plan.holen(nummer, || {
            self.netz_speicher.aktualisieren(&self.projekt);
            klemmenplan_mit(&self.projekt, self.netz_speicher.listen())
        });
        if plan.is_empty() {
            ui.label("Keine Klemmen im Plan. Klemmen heißen z. B. „-X1:1“.");
        }
        egui::ScrollArea::vertical()
            .max_height(520.0)
            .show(ui, |ui| {
                self.kopf_zeichnen(ui);
                for l in plan.iter() {
                    ui.add_space(8.0);
                    if let Some(id) = leiste_zeichnen(ui, l, self.klemmenplan.wahl) {
                        self.klemmenplan.wahl = Some(id);
                    }
                    for h in &l.hinweise {
                        ui.colored_label(ui.visuals().warn_fg_color, h);
                    }
                }
            });
        ui.separator();
        self.funktion_bearbeiten(ui, &plan);
        ui.horizontal(|ui| {
            if ui.button("Als CSV speichern").clicked() {
                self.klemmenplan.meldung = Some(self.csv_speichern("klemmen"));
            }
            if ui
                .button("CSV einlesen …")
                .on_hover_text(
                    "Spalten: Leiste; Klemme; Funktion. Neue Klemmen kommen auf ein neues Blatt.",
                )
                .clicked()
                && let Some(m) = self.csv_einlesen(modul_schrank::einlesen::klemmen)
            {
                self.klemmenplan.meldung = Some(m);
            }
            if let Some(m) = &self.klemmenplan.meldung {
                ui.label(m);
            }
        });
        ui.weak(
            "Annahme: Anschluss 1 = Ziel links (Schrank), Anschluss 2 = Ziel rechts (Feld). \
             PE-Klemmen sind sicherheitsrelevant.",
        );
    }

    /// Kopf wie auf dem Prüfungsblatt: Titel, Projekt, Name, Datum.
    fn kopf_zeichnen(&self, ui: &mut egui::Ui) {
        let breite: f32 = SPALTEN.iter().sum();
        // Obere Zeile höher: kleine Überschrift + Eintrag
        let oben = 32.0;
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(breite, oben + ZEILE + 4.0), Sense::hover());
        let maler = ui.painter_at(rect.expand(1.0));
        let linie = Stroke::new(1.0_f32, Color32::BLACK);
        maler.rect_filled(rect, 0.0, Color32::WHITE);
        maler.rect_stroke(rect, 0.0, linie, egui::StrokeKind::Inside);
        let mitte_y = rect.top() + oben;
        maler.line_segment(
            [
                Pos2::new(rect.left(), mitte_y),
                Pos2::new(rect.right(), mitte_y),
            ],
            linie,
        );
        let sf = &self.projekt.schriftfeld;
        // Platzhalter wie {datum} zeigen wir nicht roh an
        let wert = |t: &str| {
            if t.contains('{') {
                String::new()
            } else {
                t.to_string()
            }
        };
        let felder = [
            ("Projekt", self.projekt.name.clone()),
            ("Name", wert(&sf.erstellt_durch)),
            ("Datum", wert(&sf.ausgabedatum)),
        ];
        let drittel = breite / 3.0;
        for (i, (titel, inhalt)) in felder.iter().enumerate() {
            let x = rect.left() + drittel * i as f32;
            if i > 0 {
                maler.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, mitte_y)], linie);
            }
            maler.text(
                Pos2::new(x + 4.0, rect.top() + 2.0),
                Align2::LEFT_TOP,
                *titel,
                FontId::proportional(9.0),
                Color32::DARK_GRAY,
            );
            maler.text(
                Pos2::new(x + 4.0, mitte_y - 3.0),
                Align2::LEFT_BOTTOM,
                inhalt,
                FontId::proportional(12.0),
                Color32::BLACK,
            );
        }
        maler.text(
            Pos2::new(rect.left() + 6.0, mitte_y + (ZEILE + 4.0) / 2.0),
            Align2::LEFT_CENTER,
            "Klemmenplan",
            FontId::proportional(16.0),
            Color32::BLACK,
        );
    }

    /// Funktion der angeklickten Klemme von Hand ändern.
    fn funktion_bearbeiten(&mut self, ui: &mut egui::Ui, plan: &[Leiste]) {
        let Some(id) = self.klemmenplan.wahl else {
            ui.weak("Klemme anklicken, um die Funktion zu ändern.");
            return;
        };
        let Some((leiste, k)) = plan
            .iter()
            .flat_map(|l| l.klemmen.iter().map(move |k| (l, k)))
            .find(|(_, k)| k.bauteil == id)
        else {
            self.klemmenplan.wahl = None;
            return;
        };
        ui.horizontal(|ui| {
            ui.strong(format!("{}:{}", leiste.name, k.nummer));
            ui.label("Funktion");
            let mut text = if k.funktion_hand {
                k.funktion.clone()
            } else {
                String::new()
            };
            let feld = egui::TextEdit::singleline(&mut text)
                .hint_text(&k.funktion)
                .desired_width(200.0);
            let antwort = ui
                .add(feld)
                .on_hover_text("Leer = Vorschlag aus dem Plan (Potenzial oder Gerät im Feld)");
            // Rückgängig: einmal beim Hineinklicken merken, nicht bei jedem Buchstaben
            if antwort.gained_focus() {
                self.verlauf.merken(&self.projekt);
            }
            if antwort.changed() {
                let _ = self.projekt.funktion_setzen(id, &text);
                self.geaendert = true;
            }
        });
    }
}

/// Eine Reihenklemme als Tabelle mit Linien. Gibt die angeklickte Klemme zurück.
fn leiste_zeichnen(
    ui: &mut egui::Ui,
    l: &Leiste,
    wahl: Option<ecad_core::Id>,
) -> Option<ecad_core::Id> {
    let breite: f32 = SPALTEN.iter().sum();
    let zeilen = l.klemmen.len() as f32 + 2.0;
    let (rect, antwort) = ui.allocate_exact_size(Vec2::new(breite, zeilen * ZEILE), Sense::click());
    if !ui.is_rect_visible(rect) {
        return None; // beim Rollen gerade nicht zu sehen
    }
    let maler = ui.painter_at(rect.expand(1.0));
    let linie = Stroke::new(1.0_f32, Color32::BLACK);
    let duenn = Stroke::new(0.5_f32, Color32::GRAY);
    let schrift = FontId::proportional(12.0);
    maler.rect_filled(rect, 0.0, Color32::WHITE);
    // Titelzeile über die ganze Breite
    maler.text(
        Pos2::new(rect.left() + 6.0, rect.top() + ZEILE / 2.0),
        Align2::LEFT_CENTER,
        format!("Reihenklemme {}", l.name),
        FontId::proportional(13.0),
        Color32::BLACK,
    );
    // Spalten-Grenzen
    let mut xs = vec![rect.left()];
    for b in SPALTEN {
        xs.push(xs.last().copied().unwrap_or_default() + b);
    }
    let y = |zeile: usize| rect.top() + ZEILE * zeile as f32;
    for (i, kopf) in KOEPFE.iter().enumerate() {
        let mitte = Pos2::new((xs[i] + xs[i + 1]) / 2.0, y(1) + ZEILE / 2.0);
        maler.text(
            mitte,
            Align2::CENTER_CENTER,
            *kopf,
            FontId::proportional(12.0),
            Color32::BLACK,
        );
    }
    // Zeilen
    for (z, k) in l.klemmen.iter().enumerate() {
        let oben = y(z + 2);
        let zelle = |i: usize| {
            Rect::from_min_max(Pos2::new(xs[i], oben), Pos2::new(xs[i + 1], oben + ZEILE))
        };
        if Some(k.bauteil) == wahl {
            maler.rect_filled(
                Rect::from_min_max(Pos2::new(xs[0], oben), Pos2::new(xs[5], oben + ZEILE)),
                0.0,
                Color32::from_rgb(255, 235, 200),
            );
        }
        let ziel = |v: &[String]| v.join(", ");
        let links = |i: usize, t: &str, farbe: Color32| {
            maler.text(
                zelle(i).left_center() + Vec2::new(4.0, 0.0),
                Align2::LEFT_CENTER,
                t,
                schrift.clone(),
                farbe,
            );
        };
        links(0, &ziel(&k.innen), Color32::BLACK);
        let f_farbe = if k.funktion_hand {
            Color32::BLACK
        } else {
            Color32::from_gray(90)
        };
        links(1, &k.funktion, f_farbe);
        links(4, &ziel(&k.aussen), Color32::BLACK);
        // Klemmennummer, Farbe wie die echte Klemme (PE grün-gelb, N blau)
        let farbe = match k.art {
            Klemmenart::Durchgang => Color32::BLACK,
            Klemmenart::Neutral => Color32::from_rgb(30, 90, 220),
            Klemmenart::Schutzleiter => Color32::from_rgb(40, 150, 40),
        };
        maler.text(
            zelle(2).center(),
            Align2::CENTER_CENTER,
            &k.nummer,
            schrift.clone(),
            farbe,
        );
        maler.line_segment([Pos2::new(xs[0], oben), Pos2::new(xs[5], oben)], duenn);
    }
    // Brücken: Punkt je Klemme, senkrechte Linie zur nächsten
    let bx = (xs[3] + xs[4]) / 2.0;
    for (z, k) in l.klemmen.iter().enumerate() {
        let mitte_y = y(z + 2) + ZEILE / 2.0;
        let gebrueckt = k.bruecke || (z > 0 && l.klemmen[z - 1].bruecke);
        if gebrueckt {
            maler.circle_filled(Pos2::new(bx, mitte_y), 3.5, Color32::BLACK);
        }
        if k.bruecke {
            maler.line_segment(
                [Pos2::new(bx, mitte_y), Pos2::new(bx, mitte_y + ZEILE)],
                Stroke::new(2.0_f32, Color32::BLACK),
            );
        }
    }
    // Rahmen, Kopf-Linien und Spalten-Linien
    maler.rect_stroke(rect, 0.0, linie, egui::StrokeKind::Inside);
    for zeile in [1, 2] {
        maler.line_segment(
            [
                Pos2::new(rect.left(), y(zeile)),
                Pos2::new(rect.right(), y(zeile)),
            ],
            linie,
        );
    }
    for x in &xs[1..5] {
        maler.line_segment([Pos2::new(*x, y(1)), Pos2::new(*x, rect.bottom())], linie);
    }
    // Klick auf eine Zeile wählt die Klemme
    let pos = antwort
        .interact_pointer_pos()
        .filter(|_| antwort.clicked())?;
    let z = ((pos.y - rect.top()) / ZEILE) as usize;
    l.klemmen.get(z.checked_sub(2)?).map(|k| k.bauteil)
}
