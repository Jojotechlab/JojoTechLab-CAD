//! Fenster "Symbole im Plan erneuern": alte und neue Zeichnung nebeneinander.
//!
//! Jeder Plan speichert seine Symbole selbst, darum behält ein alter Plan die alten.
//! Verglichen wird mit den eingebauten Symbolen und mit "Meine Symbole".

use super::*;
use ecad_core::{SymbolDef, SymbolUnterschied};

/// Größe der Vorschaubilder: Der Unterschied soll gut zu sehen sein.
const BILD: f32 = 64.0;

#[derive(Default)]
pub(crate) struct ErneuernFenster {
    pub offen: bool,
    /// So viele alte Symbole hatte der Plan beim Öffnen (Hinweis in der Statuszeile)
    pub hinweis: usize,
    /// Haken von Hand gesetzt oder entfernt: Symbol → an/aus
    haken: BTreeMap<String, bool>,
    meldung: Option<String>,
    /// Symbole, die sich nicht erneuern ließen, mit Grund
    abgelehnt: Vec<String>,
}

impl ElektroCadApp {
    /// Anderer Plan: Hinweis zählen, alte Meldung und Haken vergessen. Gemeint sind nur
    /// eingebaute Symbole, die der Plan benutzt und die noch die gleichen Anschlüsse haben.
    pub(crate) fn alte_symbole_zaehlen(&mut self) {
        let alt = self.projekt.symbole_vergleichen(vorschau::eingebaut);
        self.mehr.erneuern = ErneuernFenster {
            offen: self.mehr.erneuern.offen,
            hinweis: alt
                .iter()
                .filter(|u| u.bauteile > 0 && u.gleiche_anschluesse())
                .count(),
            ..Default::default()
        };
    }

    /// Hinweis in der Statuszeile nach dem Öffnen eines alten Plans.
    pub(crate) fn erneuern_hinweis(&mut self, ui: &mut egui::Ui) {
        let text = match self.mehr.erneuern.hinweis {
            0 => return,
            1 => "1 altes Symbol im Plan: erneuern …".to_string(),
            n => format!("{n} alte Symbole im Plan: erneuern …"),
        };
        if ui
            .link(text)
            .on_hover_text("Im Programm sind diese Symbole inzwischen anders gezeichnet")
            .clicked()
        {
            self.erneuern_oeffnen();
        }
        ui.separator();
    }

    pub(crate) fn erneuern_oeffnen(&mut self) {
        self.meine_symbole_laden();
        self.mehr.erneuern = ErneuernFenster {
            offen: true,
            ..Default::default()
        };
    }

    /// Aktuelles Symbol mit diesem Namen: eingebaut oder aus "Meine Symbole".
    fn aktuelles_symbol(&self, name: &str) -> Option<&SymbolDef> {
        vorschau::eingebaut(name).or_else(|| self.meine.liste.get(name))
    }

    pub(crate) fn erneuern_fenster(&mut self, ctx: &egui::Context) {
        if !self.mehr.erneuern.offen {
            return;
        }
        let mut offen = true;
        egui::Window::new("Symbole im Plan erneuern")
            .open(&mut offen)
            .default_width(560.0)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| self.erneuern_zeigen(ui));
        self.mehr.erneuern.offen = offen;
    }

    fn erneuern_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.label(
            "Jeder Plan speichert seine Symbole selbst. Neue Zeichnungen kommen \
             nur hinein, wenn du sie hier erneuerst.",
        );
        if let Some(m) = &self.mehr.erneuern.meldung {
            ui.strong(m);
        }
        for grund in &self.mehr.erneuern.abgelehnt {
            ui.colored_label(ui.visuals().warn_fg_color, grund);
        }
        ui.separator();
        let alle = self
            .projekt
            .symbole_vergleichen(|n| self.aktuelles_symbol(n));
        if alle.is_empty() {
            ui.label("Alle Symbole in diesem Plan sind aktuell.");
            return;
        }
        let mut haken = std::mem::take(&mut self.mehr.erneuern.haken);
        let gewaehlt = |haken: &BTreeMap<String, bool>, u: &SymbolUnterschied| {
            let von_hand = haken.get(&u.symbol).copied();
            // Andere Anschlüsse: vielleicht ein ganz anderes Symbol, nicht von selbst
            von_hand.unwrap_or_else(|| u.gleiche_anschluesse())
        };
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .show(ui, |ui| {
                let gitter = egui::Grid::new("symbole_erneuern").num_columns(6);
                gitter.striped(true).show(ui, |ui| {
                    for titel in [
                        "",
                        "Im Plan",
                        "Neu",
                        "Symbol",
                        "Bauteile",
                        "Was ist anders?",
                    ] {
                        ui.strong(titel);
                    }
                    ui.end_row();
                    for u in &alle {
                        let mut an = gewaehlt(&haken, u);
                        if ui.checkbox(&mut an, "").changed() {
                            haken.insert(u.symbol.clone(), an);
                        }
                        let im_plan = self.projekt.symbole.get(&u.symbol);
                        vorschau::symbol_vorschau(ui, im_plan, BILD);
                        vorschau::symbol_vorschau(ui, self.aktuelles_symbol(&u.symbol), BILD);
                        ui.label(seitenleiste::anzeigename(&u.symbol));
                        match u.bauteile {
                            0 => ui.weak("nicht benutzt"),
                            n => ui.label(n.to_string()),
                        };
                        let was = ui.label(u.text());
                        if !u.gleiche_anschluesse() {
                            was.on_hover_text(
                                "Andere Anschlüsse: Heißt hier nur etwas anderes genauso?\n\
                                 Dann den Haken weglassen.",
                            );
                        }
                        ui.end_row();
                    }
                });
            });
        ui.separator();
        let namen: Vec<&str> = alle
            .iter()
            .filter(|u| gewaehlt(&haken, u))
            .map(|u| u.symbol.as_str())
            .collect();
        ui.horizontal(|ui| {
            let knopf = egui::Button::new(format!("Erneuern ({})", namen.len()));
            if ui.add_enabled(!namen.is_empty(), knopf).clicked() {
                self.symbole_erneuern(&namen);
            }
            ui.weak("Leitungen gehen mit, Verbindungen bleiben gleich.");
        });
        self.mehr.erneuern.haken = haken;
    }

    /// Diese Symbole ersetzen, alles zusammen ist ein Schritt für "Rückgängig".
    fn symbole_erneuern(&mut self, namen: &[&str]) {
        let aktuell = namen.iter().filter_map(|n| self.aktuelles_symbol(n));
        let neue: Vec<SymbolDef> = aktuell.cloned().collect();
        let vorher = self.projekt.clone();
        let u = ecad_format::symbole::uebernehmen(&mut self.projekt, neue, true);
        self.mehr.erneuern.abgelehnt = u.abgelehnt;
        let was = match u.ersetzt.len() {
            0 => return,
            1 => "1 Symbol".to_string(),
            n => format!("{n} Symbole"),
        };
        self.verlauf.merken(&vorher);
        self.geaendert = true;
        self.mehr.erneuern.meldung = Some(format!("{was} erneuert. Zurück mit Strg+Z."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> ElektroCadApp {
        let mut app = ElektroCadApp::neu();
        app.db = Some(ecad_lib::Datenbank::im_speicher().unwrap());
        app
    }

    #[test]
    fn alter_plan_bekommt_neue_symbole() {
        let mut app = app();
        app.alte_symbole_zaehlen();
        assert_eq!(app.mehr.erneuern.hinweis, 0, "neuer Plan ist aktuell");
        // Alter Plan: Schließer und Öffner anders gezeichnet, Lampe mit anderen
        // Anschlüssen. Den Öffner benutzt der Plan nicht, er zählt nicht mit.
        for name in ["schliesser", "oeffner"] {
            let s = app.projekt.symbole.get_mut(name).unwrap();
            s.grafik.clear();
        }
        let lampe = app.projekt.symbole.get_mut("lampe").unwrap();
        lampe.pins.pop();
        app.alte_symbole_zaehlen();
        assert_eq!(app.mehr.erneuern.hinweis, 1);
        let alt = app.projekt.clone();
        app.symbole_erneuern(&["schliesser"]);
        let neu = &app.projekt.symbole["schliesser"];
        assert_eq!(Some(neu), vorschau::eingebaut("schliesser"));
        assert_eq!(app.projekt.blaetter, alt.blaetter);
        assert!(app.geaendert);
        let meldung = app.mehr.erneuern.meldung.clone().unwrap();
        assert!(meldung.starts_with("1 Symbol erneuert"), "{meldung}");
        app.rueckgaengig(false);
        assert_eq!(app.projekt, alt);
    }

    #[test]
    fn auch_meine_symbole_zaehlen() {
        let mut app = app();
        let mut meins = vorschau::eingebaut("lampe").unwrap().clone();
        meins.name = "meine_lampe".into();
        app.projekt.symbol_hinzufuegen(meins.clone()).unwrap();
        meins.grafik.clear();
        app.meine_symbole_speichern(&meins);
        app.erneuern_oeffnen();
        let aktuell = |n: &str| app.aktuelles_symbol(n);
        let alt = app.projekt.symbole_vergleichen(aktuell);
        assert_eq!(alt.len(), 1);
        app.symbole_erneuern(&["meine_lampe"]);
        assert_eq!(app.projekt.symbole["meine_lampe"], meins);
    }

    #[test]
    fn fenster_zeichnet_alte_und_neue() {
        let mut app = app();
        app.projekt
            .symbole
            .get_mut("oeffner")
            .unwrap()
            .grafik
            .clear();
        app.erneuern_oeffnen();
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.erneuern_fenster(ctx));
        assert!(app.mehr.erneuern.offen);
        assert!(!app.geaendert, "nur ansehen ändert nichts");
    }
}
