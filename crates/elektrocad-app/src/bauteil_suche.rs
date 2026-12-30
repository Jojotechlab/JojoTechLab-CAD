//! Fenster "Bauteile": suchen (eigene Teile und Hersteller-Kataloge), Daten
//! ansehen, setzen oder einem Bauteil im Plan zuweisen.

use super::*;
use ecad_lib::Eintrag;

/// So viele Treffer zeigt die Liste höchstens.
const MAX_TREFFER: usize = 200;
/// So lange nach dem letzten Tastendruck wird gesucht (Sekunden).
/// Bei 100.000 Artikeln dauert eine Suche sonst länger als das Tippen.
const PAUSE: f64 = 0.2;

/// Zustand der Suche.
#[derive(Default)]
pub(crate) struct BauteilSuche {
    pub(crate) text: String,
    /// "" = alle
    hersteller: String,
    nur_mit_symbol: bool,
    treffer: Vec<Eintrag>,
    /// Anzahl aller Treffer, auch der nicht gezeigten
    gesamt: usize,
    /// Auswahl-Liste der Hersteller
    hersteller_liste: Vec<String>,
    symbolnamen: Vec<String>,
    /// Markierte Zeile (unten stehen ihre Daten)
    gewaehlt: Option<Eintrag>,
    /// Wann gesucht wird (Zeit aus egui)
    faellig: Option<f64>,
}

/// Was in der Liste oder in den Daten angeklickt wurde.
enum Klick {
    Zeigen(Eintrag),
    Setzen(Eintrag),
    Zuweisen(Eintrag),
    Symbol(Eintrag, String),
    Footprint(String, String),
}

impl ElektroCadApp {
    /// Fenster beim Start öffnen (ELEKTROCAD_BAUTEILE, ELEKTROCAD_KATALOG).
    pub(crate) fn bauteile_aus_umgebung(&mut self) {
        // Für Tests und Screenshots: Bauteil-Fenster mit Suchtext öffnen
        if let Ok(text) = std::env::var("ELEKTROCAD_BAUTEILE") {
            self.db_offen = true;
            self.suche.text = text;
            self.db_suchen();
        }
        // Für Tests und Screenshots: Katalog-Datei ansehen
        if let Some(pfad) = std::env::var_os("ELEKTROCAD_KATALOG") {
            self.kataloge_laden();
            self.kat.datei_waehlen(pfad.into());
        }
    }

    /// Suchen und die Auswahl-Listen neu holen.
    pub(crate) fn db_suchen(&mut self) {
        self.db_oeffnen();
        if let Some(db) = &self.db {
            self.suche.hersteller_liste = db.hersteller().unwrap_or_default();
            self.suche.symbolnamen = db.symbolnamen().unwrap_or_default();
            // Hersteller weg (Katalog gelöscht)? Dann wieder alle zeigen
            if !self.suche.hersteller_liste.contains(&self.suche.hersteller) {
                self.suche.hersteller.clear();
            }
        }
        self.nur_suchen();
    }

    fn nur_suchen(&mut self) {
        self.suche.faellig = None;
        let Some(db) = &self.db else {
            return;
        };
        let suche = ecad_lib::Suche {
            text: self.suche.text.clone(),
            hersteller: self.suche.hersteller.clone(),
            nur_mit_symbol: self.suche.nur_mit_symbol,
            grenze: MAX_TREFFER,
        };
        match db.suchen_mit(&suche) {
            Ok(t) => {
                // Symbole für die Bilder nachladen
                for e in &t.liste {
                    if !e.symbol.is_empty()
                        && !self.db_symbole.contains_key(&e.symbol)
                        && let Some(sym) = symbol_zu(db, &e.symbol)
                    {
                        self.db_symbole.insert(e.symbol.clone(), sym);
                    }
                }
                // Markierte Zeile auf neuen Stand bringen
                if let Some(id) = self.suche.gewaehlt.as_ref().and_then(|e| e.id) {
                    self.suche.gewaehlt = db.bauteil(id).ok().flatten();
                }
                self.suche.treffer = t.liste;
                self.suche.gesamt = t.gesamt;
            }
            Err(e) => self.db_meldung = Some(e.to_string()),
        }
    }

    pub(crate) fn bauteile_fenster(&mut self, ctx: &egui::Context) {
        if !self.db_offen {
            return;
        }
        // Kurze Pause beim Tippen abwarten
        if let Some(t) = self.suche.faellig {
            let jetzt = ctx.input(|i| i.time);
            if jetzt >= t {
                self.nur_suchen();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(t - jetzt));
            }
        }
        let mut offen = self.db_offen;
        let mut klick = None;
        egui::Window::new("Bauteile")
            .open(&mut offen)
            .default_width(720.0)
            .show(ctx, |ui| {
                self.such_zeile(ui);
                if let Some(m) = &self.db_meldung {
                    ui.colored_label(egui::Color32::LIGHT_BLUE, m);
                }
                ui.separator();
                klick = self.treffer_liste(ui);
                ui.separator();
                if let Some(k) = self.bauteil_daten(ui) {
                    klick = Some(k);
                }
            });
        match klick {
            Some(Klick::Zeigen(e)) => self.suche.gewaehlt = Some(e),
            Some(Klick::Setzen(e)) => self.db_teil_waehlen(&e),
            Some(Klick::Zuweisen(e)) => self.artikel_zuweisen(&e),
            Some(Klick::Symbol(e, name)) => self.symbol_zuordnen(e, name),
            Some(Klick::Footprint(name, symbol)) => self.fp.zeigen(&name, &symbol),
            None => {}
        }
        self.db_offen = offen;
    }

    /// Suchfeld, Filter und Knopf "Kataloge".
    fn such_zeile(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Suchen:");
            let feld = ui.add(
                egui::TextEdit::singleline(&mut self.suche.text)
                    .hint_text("z. B. schütz 24V oder Artikelnummer")
                    .desired_width(230.0),
            );
            if feld.changed() {
                self.suche.faellig = Some(ui.input(|i| i.time) + PAUSE);
            }
            let vorher = (self.suche.hersteller.clone(), self.suche.nur_mit_symbol);
            let gewaehlt = match self.suche.hersteller.as_str() {
                "" => "Alle Hersteller",
                h => h,
            };
            egui::ComboBox::from_id_salt("suche_hersteller")
                .selected_text(gewaehlt)
                .show_ui(ui, |ui| {
                    let wahl = &mut self.suche.hersteller;
                    ui.selectable_value(wahl, String::new(), "Alle Hersteller");
                    for h in &self.suche.hersteller_liste {
                        ui.selectable_value(wahl, h.clone(), h);
                    }
                });
            ui.checkbox(&mut self.suche.nur_mit_symbol, "nur mit Symbol")
                .on_hover_text("Nur Teile, die sich direkt in den Plan setzen lassen");
            if vorher != (self.suche.hersteller.clone(), self.suche.nur_mit_symbol) {
                self.nur_suchen();
            }
            if ui
                .button("Kataloge …")
                .on_hover_text("Hersteller-Kataloge importieren (BMEcat, CSV) oder löschen")
                .clicked()
            {
                self.fenster_oeffnen(stufen::Funktion::Kataloge);
            }
        });
        let (gezeigt, gesamt) = (self.suche.treffer.len(), self.suche.gesamt);
        ui.weak(if gesamt > gezeigt {
            format!(
                "{gesamt} Treffer, die ersten {gezeigt} werden gezeigt. Mehr Wörter grenzen ein."
            )
        } else {
            format!("{gesamt} Treffer")
        });
    }

    fn treffer_liste(&self, ui: &mut egui::Ui) -> Option<Klick> {
        let mut klick = None;
        let markiert = self.suche.gewaehlt.as_ref().and_then(|e| e.id);
        let liste = egui::ScrollArea::both()
            .id_salt("db_liste")
            .auto_shrink([false, true])
            .max_height(300.0);
        liste.show(ui, |ui| {
            egui::Grid::new("db_treffer")
                .num_columns(7)
                .striped(true)
                .show(ui, |ui| {
                    for t in [
                        "Bild",
                        "Kb",
                        "Bezeichnung",
                        "Hersteller",
                        "Artikel",
                        "Footprint",
                    ] {
                        ui.strong(t);
                    }
                    ui.label("");
                    ui.end_row();
                    for e in &self.suche.treffer {
                        let bild =
                            vorschau::symbol_vorschau(ui, self.db_symbole.get(&e.symbol), 32.0);
                        if bild.clicked() && !e.symbol.is_empty() {
                            klick = Some(Klick::Setzen(e.clone()));
                        }
                        ui.label(&e.kennbuchstabe);
                        // Lange Katalog-Texte kürzen, unten steht alles
                        let kurz: String = e.bezeichnung.chars().take(48).collect();
                        let kurz = if kurz.len() < e.bezeichnung.len() {
                            format!("{kurz}…")
                        } else {
                            kurz
                        };
                        if ui
                            .selectable_label(markiert == e.id, kurz)
                            .on_hover_text("Daten ansehen")
                            .clicked()
                        {
                            klick = Some(Klick::Zeigen(e.clone()));
                        }
                        ui.label(&e.hersteller);
                        ui.label(&e.artikelnummer);
                        // Klick auf den Footprint: Vorschau öffnen
                        if e.footprint.is_empty() {
                            ui.weak("–");
                        } else if ui
                            .link(&e.footprint)
                            .on_hover_text("Footprint ansehen")
                            .clicked()
                        {
                            klick = Some(Klick::Footprint(e.footprint.clone(), e.symbol.clone()));
                        }
                        if ui
                            .add_enabled(!e.symbol.is_empty(), egui::Button::new("Setzen"))
                            .on_disabled_hover_text(
                                "Noch kein Symbol: Zeile anklicken und unten ein Symbol wählen",
                            )
                            .clicked()
                        {
                            klick = Some(Klick::Setzen(e.clone()));
                        }
                        ui.end_row();
                    }
                });
        });
        klick
    }

    /// Daten der markierten Zeile.
    fn bauteil_daten(&self, ui: &mut egui::Ui) -> Option<Klick> {
        let Some(e) = &self.suche.gewaehlt else {
            ui.weak("Zeile anklicken: hier stehen dann alle Daten.");
            return None;
        };
        let mut klick = None;
        ui.strong(&e.bezeichnung);
        ui.horizontal_wrapped(|ui| {
            ui.label("Symbol:");
            let name = if e.symbol.is_empty() {
                "(keins)"
            } else {
                &e.symbol
            };
            egui::ComboBox::from_id_salt("teil_symbol")
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for n in &self.suche.symbolnamen {
                        if ui.selectable_label(*n == e.symbol, n).clicked() && *n != e.symbol {
                            klick = Some(Klick::Symbol(e.clone(), n.clone()));
                        }
                    }
                })
                .response
                .on_hover_text("Bei Katalog-Artikeln ist das Symbol ein Vorschlag: bitte prüfen");
            if ui
                .add_enabled(!e.symbol.is_empty(), egui::Button::new("Setzen"))
                .clicked()
            {
                klick = Some(Klick::Setzen(e.clone()));
            }
            let ziel = self.markiertes_kennzeichen();
            let text = match &ziel {
                Some(k) => format!("{k} zuweisen"),
                None => "Zuweisen".into(),
            };
            if ui
                .add_enabled(ziel.is_some(), egui::Button::new(text))
                .on_hover_text("Artikel beim markierten Bauteil eintragen (für die Stückliste)")
                .on_disabled_hover_text("Erst im Plan ein Bauteil markieren")
                .clicked()
            {
                klick = Some(Klick::Zuweisen(e.clone()));
            }
            // Nur echte Web-Adressen öffnen, und nur auf Klick
            if e.datenblatt.starts_with("https://") || e.datenblatt.starts_with("http://") {
                ui.hyperlink_to("Datenblatt (Internet)", &e.datenblatt)
                    .on_hover_text(&e.datenblatt);
            }
        });
        let daten = egui::ScrollArea::vertical()
            .id_salt("db_daten")
            .auto_shrink([false, true])
            .max_height(170.0);
        daten.show(ui, |ui| {
            egui::Grid::new("teil_daten")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    let felder = [
                        ("Hersteller", &e.hersteller),
                        ("Artikelnummer", &e.artikelnummer),
                        ("EAN", &e.ean),
                        ("Klasse", &e.klasse),
                    ];
                    for (name, wert) in felder.iter().filter(|f| !f.1.is_empty()) {
                        ui.label(*name);
                        ui.label(*wert);
                        ui.end_row();
                    }
                    for m in &e.merkmale {
                        ui.label(&m.name);
                        ui.label(m.wert_text());
                        ui.end_row();
                    }
                });
            if !e.beschreibung.is_empty() {
                ui.add(egui::Label::new(&e.beschreibung).wrap());
            }
        });
        klick
    }

    /// Kennzeichen des markierten Bauteils, z. B. "-K1".
    fn markiertes_kennzeichen(&self) -> Option<String> {
        let Some(Treffer::Bauteil(id)) = self.auswahl else {
            return None;
        };
        let teile = &self.projekt.blatt(self.blatt)?.bauteile;
        let teil = teile.iter().find(|t| t.id == id)?;
        (!self.projekt.ist_unterbrechung(teil)).then(|| teil.kennzeichen.clone())
    }

    /// Artikel beim markierten Bauteil eintragen.
    fn artikel_zuweisen(&mut self, e: &Eintrag) {
        let (Some(Treffer::Bauteil(id)), Some(bmk)) = (self.auswahl, self.markiertes_kennzeichen())
        else {
            return;
        };
        let vorher = self.projekt.clone();
        self.db_meldung = Some(match self.projekt.artikel_setzen(id, Some(artikel(e))) {
            Ok(()) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                format!("{bmk}: \"{}\" eingetragen", e.bezeichnung)
            }
            Err(f) => f.to_string(),
        });
    }

    /// Symbol von Hand wählen. Ein neuer Katalog-Import lässt es dann stehen.
    fn symbol_zuordnen(&mut self, mut e: Eintrag, name: String) {
        let Some(db) = &self.db else {
            return;
        };
        if e.kennbuchstabe.is_empty()
            && let Ok(Some(s)) = db.symbol(&name)
        {
            e.kennbuchstabe = s.kennbuchstabe;
        }
        e.symbol = name;
        self.db_meldung = db.bauteil_speichern(&e).err().map(|f| f.to_string());
        self.nur_suchen();
    }
}

/// Symbol zu einem Teil aus der Datenbank. Eingebaute kommen vom Programm: In der
/// Datenbank kann noch eine alte Zeichnung stehen.
pub(crate) fn symbol_zu(db: &ecad_lib::Datenbank, name: &str) -> Option<ecad_core::SymbolDef> {
    let eingebaut = vorschau::eingebaut(name).cloned();
    eingebaut.or_else(|| db.symbol(name).ok().flatten())
}

/// Bestell-Angaben für den Plan. Footprint und Pin-Pad-Zuordnung für die Platine.
pub(crate) fn artikel(e: &Eintrag) -> ecad_core::Artikel {
    ecad_core::Artikel {
        bezeichnung: e.bezeichnung.clone(),
        hersteller: e.hersteller.clone(),
        artikelnummer: e.artikelnummer.clone(),
        footprint: e.footprint.clone(),
        pinbelegung: e.pinbelegung.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> ElektroCadApp {
        let mut app = ElektroCadApp::neu();
        let db = ecad_lib::Datenbank::im_speicher().unwrap();
        db.beispiel_fuellen().unwrap();
        app.db = Some(db);
        app
    }

    #[test]
    fn artikel_dem_markierten_bauteil_zuweisen() {
        let mut app = app();
        app.suche.text = "bsp-la-e27".into();
        app.db_suchen();
        assert_eq!(app.suche.gesamt, 1);
        let lampe = app.suche.treffer[0].clone();
        app.auswahl = None;
        app.artikel_zuweisen(&lampe);
        let teil = app.projekt.blatt(app.blatt).unwrap().bauteile[0].clone();
        app.auswahl = Some(Treffer::Bauteil(teil.id));
        assert_eq!(app.markiertes_kennzeichen(), Some(teil.kennzeichen));
        app.artikel_zuweisen(&lampe);
        let neu = &app.projekt.blatt(app.blatt).unwrap().bauteile[0];
        assert_eq!(neu.artikel.as_ref().unwrap().artikelnummer, "BSP-LA-E27");
        assert!(app.verlauf.kann_zurueck());
    }

    #[test]
    fn eingebautes_symbol_kommt_vom_programm() {
        let mut app = app();
        let lampe = vorschau::eingebaut("lampe");
        // In der Datenbank steht noch eine alte Zeichnung
        let mut alt = lampe.unwrap().clone();
        alt.grafik.clear();
        app.db.as_ref().unwrap().symbol_speichern(&alt).unwrap();
        app.suche.text = "bsp-la-e27".into();
        app.db_suchen();
        assert_eq!(app.db_symbole.get("lampe"), lampe, "Bild in der Liste");
        // Plan ohne dieses Symbol: Er bekommt die aktuelle Zeichnung
        app.projekt = ecad_core::Projekt::neu("Leer");
        let teil = app.suche.treffer[0].clone();
        app.db_teil_waehlen(&teil);
        assert_eq!(app.projekt.symbole.get("lampe"), lampe);
    }

    #[test]
    fn symbol_von_hand_macht_setzbar() {
        let mut app = app();
        let db = app.db.as_ref().unwrap();
        let neu = Eintrag {
            bezeichnung: "Sonderteil".into(),
            ..Eintrag::default()
        };
        db.bauteil_speichern(&neu).unwrap();
        app.suche.text = "sonderteil".into();
        app.db_suchen();
        let e = app.suche.treffer[0].clone();
        app.suche.gewaehlt = Some(e.clone());
        app.symbol_zuordnen(e, "lampe".into());
        let e = app.suche.gewaehlt.clone().unwrap();
        assert_eq!(e.symbol, "lampe");
        assert_eq!(e.kennbuchstabe, "E", "kommt vom Symbol");
        app.db_teil_waehlen(&e);
        assert_eq!(app.symbol_wahl, "lampe");
    }
}
