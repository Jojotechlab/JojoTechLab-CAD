//! Maus-Eingabe, Auswahl, Rückgängig (ausgelagert aus main.rs, unverändert).

use super::*;

impl ElektroCadApp {
    /// Maus auf der Zeichenfläche: je nach Werkzeug auswählen, ziehen, setzen, zeichnen.
    /// `start` = wo die Maustaste gedrückt wurde (Welt-Koordinaten).
    pub(crate) fn maus_eingabe(&mut self, antwort: &egui::Response, start: Option<Punkt>) {
        let links = egui::PointerButton::Primary;
        let Some(p) = self.maus_welt else {
            return;
        };
        match self.werkzeug {
            "Einfügen" => {
                if antwort.clicked_by(links) {
                    self.einfuegen_klick(p);
                }
            }
            "Text" => {
                if antwort.clicked_by(links) {
                    self.text_klick(p);
                }
            }
            "Auswahl" => {
                // Mehrere Teile: Rahmen, Umschalt+Klick, Gruppe ziehen
                if self.gruppe_maus(antwort, start, p) {
                    return;
                }
                if antwort.clicked_by(links) {
                    // Klick auf einen Anschluss (roter Kreis): neue Leitung beginnt dort
                    if let Some(a) = self.fang {
                        self.werkzeug = "Leitung";
                        self.leitung_punkte = vec![a.punkt()];
                        return;
                    }
                    self.auswahl = self.treffer_bei(p);
                    self.auswahl_geaendert();
                }
                if antwort.drag_started_by(links) {
                    let s = start.unwrap_or(p);
                    if let Some(Treffer::Bauteil(id)) = self.treffer_bei(s)
                        && let Some(t) = self.projekt.bauteil_nach_id(id)
                    {
                        self.verlauf.merken(&self.projekt);
                        self.ziehen = Some((id, t.lage.position - s.auf_raster(self.raster())));
                        self.auswahl = Some(Treffer::Bauteil(id));
                        self.auswahl_geaendert();
                    }
                }
                if let Some((id, abstand)) = self.ziehen {
                    if antwort.dragged_by(links) {
                        let ziel = (p + abstand).auf_raster(self.raster());
                        self.bauteil_schieben(id, ziel);
                    }
                    if antwort.drag_stopped() {
                        self.ziehen = None;
                        // Losgelassen: ab jetzt hängt alles, was hier anliegt
                        self.verschiebung = None;
                    }
                }
            }
            "Symbol" => {
                let gegenstueck = self.gegenstueck_wartet().map(|t| t.id);
                if let (true, Some(teil)) = (antwort.clicked_by(links), gegenstueck) {
                    self.gegenstueck_klick(teil, p);
                } else if antwort.clicked_by(links) {
                    let kb = self
                        .projekt
                        .symbole
                        .get(&self.symbol_wahl)
                        .map(|s| s.kennbuchstabe.clone());
                    // Teil aus der Datenbank gewählt? Dann dessen Kennbuchstabe + Artikel
                    let artikel = self
                        .artikel_wahl
                        .as_ref()
                        .filter(|(sym, _, _)| *sym == self.symbol_wahl)
                        .cloned();
                    let kb = match &artikel {
                        Some((_, k, _)) if !k.is_empty() => Some(k.clone()),
                        _ => kb,
                    };
                    if let Some(kb) = kb {
                        self.verlauf.merken(&self.projekt);
                        let unterbrechung = self
                            .projekt
                            .symbole
                            .get(&self.symbol_wahl)
                            .is_some_and(|s| s.art == ecad_core::SymbolArt::Unterbrechung);
                        let bmk = if unterbrechung {
                            self.projekt.naechste_unterbrechung()
                        } else if self.symbol_ist_klemme() {
                            self.projekt.naechste_klemme(self.markierte_leiste())
                        } else {
                            self.projekt.naechstes_kennzeichen(&kb)
                        };
                        let lage = ecad_core::Lage::bei(p);
                        match self
                            .projekt
                            .bauteil_setzen(self.blatt, &self.symbol_wahl, bmk, lage)
                        {
                            Ok(id) => {
                                if let Some((_, _, a)) = artikel {
                                    let _ = self.projekt.artikel_setzen(id, Some(a));
                                }
                                self.auswahl = Some(Treffer::Bauteil(id));
                                self.auswahl_geaendert();
                                self.geaendert = true;
                            }
                            Err(e) => self.bearbeiten_meldung = Some(e.to_string()),
                        }
                    }
                }
            }
            "Raum" => {
                if antwort.clicked_by(links) {
                    match self.raum_start.take() {
                        Some(a) if a.x != p.x && a.y != p.y => {
                            self.verlauf.merken(&self.projekt);
                            let name = self.projekt.naechster_raumname(self.blatt);
                            if let Ok(id) = self.projekt.raum_anlegen(self.blatt, name, a, p) {
                                self.auswahl = Some(Treffer::Raum(id));
                                self.geaendert = true;
                            }
                        }
                        Some(a) => self.raum_start = Some(a),
                        None => self.raum_start = Some(p),
                    }
                }
            }
            "Leitung" => {
                if antwort.double_clicked() {
                    self.leitung_fertig();
                } else if antwort.clicked_by(links) {
                    self.leitung_klick(p);
                }
            }
            _ => {}
        }
    }

    /// Gezeichnete Leitung ins Projekt übernehmen (ab 2 Punkten).
    pub(crate) fn leitung_fertig(&mut self) {
        let punkte = std::mem::take(&mut self.leitung_punkte);
        if punkte.len() >= 2 {
            self.verlauf.merken(&self.projekt);
            if self.projekt.leitung_ziehen(self.blatt, &punkte).is_ok() {
                self.geaendert = true;
            }
        }
    }

    /// Markiertes Objekt löschen.
    pub(crate) fn auswahl_loeschen(&mut self) {
        if self.gruppe_loeschen() {
            return;
        }
        let Some(t) = self.auswahl.take() else {
            return;
        };
        self.verlauf.merken(&self.projekt);
        let _ = match t {
            Treffer::Bauteil(id) => self.projekt.bauteil_loeschen(id),
            Treffer::Leitung(id) => self.projekt.leitung_loeschen(id),
            Treffer::Raum(id) => self.projekt.raum_loeschen(id),
            Treffer::Text(id) => self.projekt.text_loeschen(id),
        };
        self.geaendert = true;
    }

    /// Markiertes Bauteil um 90° drehen.
    pub(crate) fn auswahl_drehen(&mut self) {
        if let Some(Treffer::Bauteil(id)) = self.auswahl {
            self.verlauf.merken(&self.projekt);
            let _ = self.projekt.bauteil_drehen(id);
            self.geaendert = true;
        }
    }

    fn symbol_ist_klemme(&self) -> bool {
        self.projekt
            .symbole
            .get(&self.symbol_wahl)
            .is_some_and(|s| s.art == SymbolArt::Klemme)
    }

    /// Klemmenleiste der markierten Klemme ("-X2"): dort geht es weiter.
    fn markierte_leiste(&self) -> Option<&str> {
        let Some(Treffer::Bauteil(id)) = self.auswahl else {
            return None;
        };
        let t = self.projekt.bauteil_nach_id(id)?;
        (self.art_von(t) == SymbolArt::Klemme)
            .then(|| t.kennzeichen.rsplit_once(':'))
            .flatten()
            .map(|(leiste, _)| leiste)
    }

    /// Rückgängig (`vor = false`) oder Wiederholen (`vor = true`).
    pub(crate) fn rueckgaengig(&mut self, vor: bool) {
        self.fb_zug_abbrechen();
        let vorher: Vec<Id> = self.projekt.blaetter.iter().map(|b| b.id).collect();
        let ok = if vor {
            self.verlauf.wiederholen(&mut self.projekt)
        } else {
            self.verlauf.rueckgaengig(&mut self.projekt)
        };
        if ok {
            // Der Hinweis "Zurück mit Strg+Z" ist erledigt
            self.datei.meldung.take_if(|m| m.contains("Strg+Z"));
            self.auswahl = None;
            self.gruppe_leeren();
            self.ziehen = None;
            self.fb.leeren();
            // Ein Blatt ist wieder da (z. B. Löschen zurück): zeigen.
            // Das gezeigte ist weg: Blatt 1 zeigen.
            let mut blaetter = self.projekt.blaetter.iter().map(|b| b.id);
            let ziel = match blaetter.clone().find(|id| !vorher.contains(id)) {
                None if self.projekt.blatt(self.blatt).is_none() => blaetter.next(),
                wieder => wieder,
            };
            if let Some(id) = ziel {
                self.eingepasst &=
                    self.projekt.format_von(id) == self.projekt.format_von(self.blatt);
                self.blatt = id;
            }
            self.geaendert = true;
        }
    }

    /// Neue Auswahl: Eingabefeld für das Kennzeichen füllen.
    pub(crate) fn auswahl_geaendert(&mut self) {
        self.bearbeiten_meldung = None;
        self.verschiebung = None;
        self.mehr.verknuepfung.nur_hier = false;
        self.kennzeichen_text = match self.auswahl {
            Some(Treffer::Bauteil(id)) => self
                .projekt
                .bauteil_nach_id(id)
                .map(|t| t.kennzeichen.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.anschluss_texte_fuellen();
    }

    /// Eigenschaften des markierten Bauteils oder der Leitung.
    pub(crate) fn auswahl_bearbeiten(&mut self, ui: &mut egui::Ui) {
        self.gruppe_bearbeiten(ui);
        match self.auswahl {
            Some(Treffer::Text(id)) => self.text_bearbeiten(ui, id),
            Some(Treffer::Bauteil(id)) => {
                let Some(t) = self.projekt.bauteil_nach_id(id).cloned() else {
                    return;
                };
                ui.horizontal(|ui| {
                    vorschau::symbol_vorschau(ui, self.projekt.symbole.get(&t.symbol), 56.0);
                    ui.heading("Bauteil");
                });
                let haus_teil = modul_haus::verteiler::teilart(&t.symbol).is_some()
                    || modul_haus::stromlaufplan::nur_haus(&t.symbol);
                egui::Grid::new("bauteil").num_columns(2).show(ui, |ui| {
                    ui.label("Kennzeichen");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.kennzeichen_text)
                                .desired_width(80.0),
                        );
                        if ui.button("Übernehmen").clicked()
                            && self.kennzeichen_text != t.kennzeichen
                        {
                            self.kennzeichen_uebernehmen(id);
                        }
                    });
                    ui.end_row();
                    self.mitgehen_zeile(ui, &t);
                    self.verknuepfung_zeile(ui, id);
                    ui.label("Symbol");
                    ui.label(&t.symbol);
                    ui.end_row();
                    self.anschluss_felder(ui, id);
                    if haus_teil || t.stromkreis.is_some() {
                        ui.label("Stromkreis");
                        let jetzt = t.stromkreis.clone().unwrap_or_else(|| "–".into());
                        let mut wahl: Option<Option<String>> = None;
                        egui::ComboBox::from_id_salt("bauteil_kreis")
                            .selected_text(&jetzt)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(t.stromkreis.is_none(), "– keiner –")
                                    .clicked()
                                {
                                    wahl = Some(None);
                                }
                                for k in &self.projekt.stromkreise {
                                    let text = format!("{}  {}", k.name, k.bezeichnung);
                                    let aktiv = t.stromkreis.as_deref() == Some(k.name.as_str());
                                    if ui.selectable_label(aktiv, text).clicked() {
                                        wahl = Some(Some(k.name.clone()));
                                    }
                                }
                            });
                        if let Some(w) = wahl {
                            let vorher = self.projekt.clone();
                            if self.projekt.stromkreis_zuordnen(id, w.as_deref()).is_ok() {
                                self.verlauf.merken(&vorher);
                                self.geaendert = true;
                            }
                        }
                        ui.end_row();
                    }
                    if let Some(q) = self
                        .projekt
                        .symbole
                        .get(&t.symbol)
                        .and_then(|s| s.quelle.clone())
                    {
                        ui.label("Herkunft");
                        ui.label(q.herkunft);
                        ui.end_row();
                        ui.label("Lizenz");
                        ui.label(q.lizenz);
                        ui.end_row();
                    }
                    if let Some(a) = &t.artikel {
                        ui.label("Artikel");
                        ui.vertical(|ui| {
                            ui.label(&a.bezeichnung);
                            ui.weak(format!("{} {}", a.hersteller, a.artikelnummer));
                            if ui.small_button("Artikel entfernen").clicked() {
                                let vorher = self.projekt.clone();
                                if self.projekt.artikel_setzen(id, None).is_ok() {
                                    self.verlauf.merken(&vorher);
                                    self.geaendert = true;
                                }
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("Position");
                    ui.label(
                        format!(
                            "X {} mm, Y {} mm",
                            t.lage.position.x.als_mm(),
                            t.lage.position.y.als_mm()
                        )
                        .replace('.', ","),
                    );
                    ui.end_row();
                });
                self.bauteil_zusatz(ui, id);
                ui.horizontal(|ui| {
                    if ui.button("Drehen (R)").clicked() {
                        self.auswahl_drehen();
                    }
                    if ui.button("Löschen (Entf)").clicked() {
                        self.auswahl_loeschen();
                    }
                });
                if self.zeigt(Funktion::SymbolEditor) && ui.button("Symbol bearbeiten …").clicked()
                {
                    self.symbol_bearbeiten(&t.symbol);
                }
                ui.weak(if haus_teil {
                    "Tipp: Gleiches Kennzeichen in Grundriss und Stromlaufplan = gleiches Gerät."
                } else {
                    "Tipp: Kontakt zum Schütz -K1 machen = Kennzeichen -K1 eintragen."
                });
            }
            Some(Treffer::Leitung(id)) => {
                ui.heading("Leitung");
                let vorher = self.projekt.clone();
                let (mut fokus, mut getippt) = (false, false);
                let mut farbe_neu = None;
                if let Ok(l) = self.projekt.leitung_mut(id) {
                    egui::Grid::new("leitung").num_columns(2).show(ui, |ui| {
                        ui.label("Nummer");
                        let f = ui
                            .add(egui::TextEdit::singleline(&mut l.nummer).hint_text("z. B. 7.3"));
                        fokus |= f.gained_focus();
                        getippt |= f.changed();
                        ui.end_row();
                        ui.label("Querschnitt mm²");
                        let f = ui.add(
                            egui::TextEdit::singleline(&mut l.querschnitt).hint_text("z. B. 1,5"),
                        );
                        fokus |= f.gained_focus();
                        getippt |= f.changed();
                        ui.end_row();
                        ui.label("Farbe");
                        egui::ComboBox::from_id_salt("leitung_farbe")
                            .selected_text(if l.farbe.is_empty() { "–" } else { &l.farbe })
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(l.farbe.is_empty(), "– (keine)")
                                    .clicked()
                                {
                                    farbe_neu = Some(String::new());
                                }
                                for (kurz, name) in modul_schrank::leitungen::FARBEN {
                                    if ui
                                        .selectable_label(
                                            l.farbe == kurz,
                                            format!("{kurz}  {name}"),
                                        )
                                        .clicked()
                                    {
                                        farbe_neu = Some(kurz.to_string());
                                    }
                                }
                            });
                        ui.end_row();
                    });
                    if let Some(f) = &farbe_neu {
                        l.farbe = f.clone();
                    }
                }
                if fokus {
                    self.verlauf.merken(&self.projekt);
                }
                self.geaendert |= getippt;
                if farbe_neu.is_some() {
                    self.verlauf.merken(&vorher);
                    self.geaendert = true;
                }
                ui.weak("Grün-gelb (GNYE) nur für den Schutzleiter PE.");
                if ui.button("Löschen (Entf)").clicked() {
                    self.auswahl_loeschen();
                }
            }
            Some(Treffer::Raum(id)) => {
                let massstab = self
                    .projekt
                    .blatt(self.blatt)
                    .and_then(|b| b.massstab)
                    .unwrap_or(1);
                ui.heading("Raum");
                let (mut fokus, mut getippt) = (false, false);
                if let Ok(r) = self.projekt.raum_mut(id) {
                    let (b, t) = r.masse_m(massstab);
                    let flaeche = r.flaeche_m2(massstab);
                    egui::Grid::new("raum").num_columns(2).show(ui, |ui| {
                        ui.label("Name");
                        let f = ui.text_edit_singleline(&mut r.name);
                        fokus = f.gained_focus();
                        getippt = f.changed();
                        ui.end_row();
                        ui.label("Größe");
                        ui.label(format!(
                            "{} × {} m = {} m²",
                            ecad_core::grundriss::zahl(b, 2),
                            ecad_core::grundriss::zahl(t, 2),
                            ecad_core::grundriss::zahl(flaeche, 1)
                        ));
                        ui.end_row();
                    });
                }
                if fokus {
                    self.verlauf.merken(&self.projekt);
                }
                self.geaendert |= getippt;
                ui.weak(format!("Maßstab 1:{massstab} (Blatt-Eigenschaften)"));
                if ui.button("Löschen (Entf)").clicked() {
                    self.auswahl_loeschen();
                }
            }
            None => return,
        }
        if let Some(m) = &self.bearbeiten_meldung {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
        ui.separator();
    }
}
