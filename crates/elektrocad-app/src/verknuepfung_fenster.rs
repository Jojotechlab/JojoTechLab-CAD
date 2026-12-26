//! Fenster "Grundriss und Stromlaufplan": Welches Gerät steht in welchem Plan, was
//! fehlt noch? Dazu die Zeile in den Eigenschaften und das Einsetzen mit der Maus.
//!
//! Die Logik steht in `modul_haus::verknuepfung` und `modul_haus::entwurf`.

use std::rc::Rc;

use super::*;
use crate::gemerkt::Gemerkt;
use crate::tabelle::Tabelle;
use ecad_core::geraet_von;
use modul_haus::entwurf;
use modul_haus::verknuepfung::{self, Geraet, Platz, Stand};

#[derive(Default)]
pub(crate) struct VerknuepfungFenster {
    pub offen: bool,
    /// Nur Geräte zeigen, bei denen etwas fehlt oder nicht passt
    nur_offene: bool,
    meldung: Option<String>,
    liste: Gemerkt<Vec<Geraet>>,
    tabelle: Tabelle,
    /// Das Gegenstück dieses Teils hängt an der Maus (Werkzeug "Symbol")
    absetzen: Option<Id>,
    /// Neues Kennzeichen nur am markierten Teil, nicht im anderen Plan
    pub nur_hier: bool,
}

/// Was in der Liste oder in den Eigenschaften angeklickt wurde.
enum Klick {
    /// (Blatt, Teil) zeigen
    Zeigen(Id, Id),
    /// Gegenstück dieses Teils einsetzen
    Einsetzen(Id),
}

/// Name des anderen Plans.
fn anderer_plan(im_grundriss: bool) -> &'static str {
    if im_grundriss {
        "Stromlaufplan"
    } else {
        "Grundriss"
    }
}

/// Adressen als Links, höchstens drei (eine Dose kann viele Klemmen haben).
fn orte_zeigen(ui: &mut egui::Ui, plaetze: &[Platz]) -> Option<Klick> {
    let mut klick = None;
    for p in plaetze.iter().take(3) {
        if ui.link(&p.ort).on_hover_text("Zeigen").clicked() {
            klick = Some(Klick::Zeigen(p.blatt, p.teil));
        }
    }
    if plaetze.len() > 3 {
        ui.weak(format!("+{}", plaetze.len() - 3));
    }
    klick
}

impl ElektroCadApp {
    /// Alle Geräte der Hausinstallation, nur bei geändertem Plan neu gesucht.
    fn verknuepfungen(&mut self) -> Rc<Vec<Geraet>> {
        let nummer = self.plan_nummer();
        let projekt = &self.projekt;
        let liste = &mut self.mehr.verknuepfung.liste;
        liste.holen(nummer, || verknuepfung::uebersicht(projekt))
    }

    pub(crate) fn verknuepfung_fenster(&mut self, ctx: &egui::Context) {
        // Anderes Werkzeug (auch nach Esc): Es hängt nichts mehr an der Maus
        if self.werkzeug != "Symbol" {
            self.mehr.verknuepfung.absetzen = None;
        }
        if !self.mehr.verknuepfung.offen {
            return;
        }
        let mut offen = true;
        egui::Window::new("Grundriss und Stromlaufplan")
            .open(&mut offen)
            .default_width(720.0)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| self.verknuepfung_zeigen(ui));
        self.mehr.verknuepfung.offen = offen;
    }

    fn verknuepfung_zeigen(&mut self, ui: &mut egui::Ui) {
        let alle = self.verknuepfungen();
        let fehlt = alle.iter().any(|g| g.stand == Stand::FehltImStromlaufplan);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(fehlt, egui::Button::new("Alle fehlenden einsetzen"))
                .on_hover_text(
                    "Neues Blatt „Stromlaufplan Haus“: je Stromkreis der LS-Schalter,\n\
                     darunter Schalter und Verbraucher. Leitungen zeichnest du selbst.",
                )
                .on_disabled_hover_text("Im Stromlaufplan fehlt nichts")
                .clicked()
            {
                self.fehlende_einsetzen();
            }
            if ui.button("Als CSV speichern").clicked() {
                self.mehr.verknuepfung.meldung = Some(self.csv_speichern("verknuepfung"));
            }
            ui.checkbox(&mut self.mehr.verknuepfung.nur_offene, "nur offene");
        });
        if let Some(m) = &self.mehr.verknuepfung.meldung {
            ui.label(m);
        }
        ui.separator();
        if alle.is_empty() {
            ui.label("Noch keine Geräte. Oben unter „Grundriss“ ein Symbol wählen und setzen.");
            return;
        }
        let nur = self.mehr.verknuepfung.nur_offene;
        let offen = |g: &&Geraet| {
            !matches!(g.stand, Stand::Verknuepft | Stand::NichtNoetig) || !g.hinweise.is_empty()
        };
        let liste: Vec<&Geraet> = alle.iter().filter(|g| !nur || offen(g)).collect();
        let warnung = ui.visuals().warn_fg_color;
        let mut klick = None;
        egui::ScrollArea::both().max_height(420.0).show(ui, |ui| {
            let kopf = [
                "Gerät",
                "Art",
                "Raum",
                "Kreis",
                "Grundriss",
                "Stromlaufplan",
                "Stand",
            ];
            let zelle = |ui: &mut egui::Ui, z: usize, s: usize| {
                let g = liste[z];
                match s {
                    0 => drop(ui.monospace(&g.kennzeichen)),
                    1 => drop(ui.label(&g.art)),
                    2 => drop(ui.label(&g.raum)),
                    3 => drop(ui.colored_label(Color32::from_rgb(90, 150, 255), &g.stromkreis)),
                    4 | 5 => {
                        let (hier, dort) = if s == 4 {
                            (&g.grundriss, &g.stromlaufplan)
                        } else {
                            (&g.stromlaufplan, &g.grundriss)
                        };
                        if !hier.is_empty() {
                            klick = orte_zeigen(ui, hier).or(klick.take());
                        } else if g.stand == Stand::NichtNoetig {
                            ui.weak("–");
                        } else if ui
                            .small_button("Einsetzen")
                            .on_hover_text("Danach auf das Blatt klicken")
                            .clicked()
                        {
                            klick = dort.first().map(|p| Klick::Einsetzen(p.teil));
                        }
                    }
                    _ if !g.hinweise.is_empty() => {
                        ui.colored_label(warnung, format!("⚠ {}", g.hinweise.join(", ")));
                    }
                    _ => match g.stand {
                        Stand::Verknuepft => drop(ui.label(g.stand.name())),
                        Stand::NichtNoetig => drop(ui.weak(g.stand.name())),
                        _ => drop(ui.colored_label(warnung, g.stand.name())),
                    },
                }
            };
            let tabelle = &mut self.mehr.verknuepfung.tabelle;
            tabelle.zeigen(ui, &kopf, liste.len(), zelle);
        });
        ui.separator();
        ui.label(verknuepfung::zusammenfassung(&alle));
        ui.weak(
            "Gleiches Kennzeichen = gleiches Gerät. Leitungen, Schutz und Querschnitte \
             prüft eine Elektrofachkraft.",
        );
        self.klick_ausfuehren(klick);
    }

    fn klick_ausfuehren(&mut self, klick: Option<Klick>) {
        match klick {
            Some(Klick::Zeigen(blatt, teil)) => self.zum_objekt(blatt, teil),
            Some(Klick::Einsetzen(teil)) => self.gegenstueck_beginnen(teil),
            None => {}
        }
    }

    fn blatt_ganz_zeigen(&mut self, blatt: Id) {
        self.blatt_wechseln(blatt);
        self.eingepasst = false;
    }

    /// Alles, was im Stromlaufplan fehlt, auf ein neues Blatt setzen und es zeigen.
    fn fehlende_einsetzen(&mut self) {
        let vorher = self.projekt.clone();
        let meldung = match entwurf::fehlende_einsetzen(&mut self.projekt) {
            Ok(blaetter) if blaetter.is_empty() => "Es fehlt nichts.".to_string(),
            Ok(blaetter) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                self.auswahl = None;
                self.auswahl_geaendert();
                self.blatt_ganz_zeigen(blaetter[0]);
                let nummern: Vec<String> = blaetter
                    .iter()
                    .filter_map(|b| self.projekt.blatt_nummer(*b))
                    .map(|n| n.to_string())
                    .collect();
                format!(
                    "Neu: Blatt {}. Jetzt die Leitungen zeichnen: Welcher Schalter welche \
                     Leuchte schaltet, weißt nur du.",
                    nummern.join(", ")
                )
            }
            Err(e) => e.to_string(),
        };
        self.mehr.verknuepfung.meldung = Some(meldung);
    }

    /// Das Gegenstück von `teil` hängt danach an der Maus. Gezeigt wird ein Blatt aus
    /// dem anderen Plan. Gibt es noch keins, kommt ein neues dazu.
    pub(crate) fn gegenstueck_beginnen(&mut self, teil: Id) {
        let Some(t) = self.projekt.bauteil_nach_id(teil).cloned() else {
            return;
        };
        let Some(symbol) = verknuepfung::partner_symbol(&self.projekt, &t) else {
            return;
        };
        let liste = self.verknuepfungen();
        let da = verknuepfung::blatt_fuer(&self.projekt, &liste, &t, self.blatt);
        if da.is_none() || !self.projekt.symbole.contains_key(symbol) {
            self.verlauf.merken(&self.projekt);
            self.geaendert = true;
            verknuepfung::symbol_holen(&mut self.projekt, symbol);
        }
        let zum_stromlaufplan = self.projekt.ist_einpolig(&t);
        let blatt = match da {
            Some(b) => Ok(b),
            None => {
                let hier = |b: &&ecad_core::Blatt| b.bauteile.iter().any(|t| t.id == teil);
                let hier = self.projekt.blaetter.iter().find(hier);
                let papier = hier.map_or(self.blatt, |b| b.id);
                entwurf::blatt_anlegen(&mut self.projekt, zum_stromlaufplan, papier)
            }
        };
        match blatt {
            Ok(b) if b != self.blatt => self.blatt_ganz_zeigen(b),
            Ok(_) => {}
            Err(e) => {
                self.bearbeiten_meldung = Some(e.to_string());
                return;
            }
        }
        self.symbol_waehlen(symbol);
        self.mehr.verknuepfung.absetzen = Some(teil);
    }

    /// Ein gewöhnliches Symbol gewählt: Das Gegenstück ist nicht mehr dran.
    pub(crate) fn gegenstueck_vergessen(&mut self) {
        self.mehr.verknuepfung.absetzen = None;
    }

    /// Das Teil, dessen Gegenstück gerade an der Maus hängt.
    pub(crate) fn gegenstueck_wartet(&self) -> Option<&ecad_core::Bauteil> {
        let teil = self.mehr.verknuepfung.absetzen?;
        let t = self.projekt.bauteil_nach_id(teil)?;
        // Inzwischen ein anderes Symbol oder ein Artikel gewählt? Dann zählt das
        let symbol = verknuepfung::partner_symbol(&self.projekt, t);
        let gleich = symbol == Some(self.symbol_wahl.as_str()) && self.artikel_wahl.is_none();
        (self.werkzeug == "Symbol" && gleich).then_some(t)
    }

    /// Klick auf das Blatt, während ein Gegenstück an der Maus hängt.
    pub(crate) fn gegenstueck_klick(&mut self, teil: Id, p: Punkt) {
        let vorher = self.projekt.clone();
        let lage = ecad_core::Lage::bei(p);
        match verknuepfung::einsetzen(&mut self.projekt, teil, self.blatt, lage) {
            Ok(neu) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                // Zu einer Dose gehören mehrere Klemmen: die nächste hängt schon dran
                if self.symbol_wahl != "klemme" {
                    self.werkzeug = "Auswahl";
                    self.gegenstueck_vergessen();
                    self.auswahl = Some(Treffer::Bauteil(neu));
                }
                self.auswahl_geaendert();
            }
            Err(e) => {
                self.projekt = vorher;
                self.bearbeiten_meldung = Some(e.to_string());
            }
        }
    }

    /// Eigenschaften: Wo steht das Gerät im anderen Plan? Fehlt es, kann man es hier
    /// einsetzen oder mit einem vorhandenen verknüpfen.
    pub(crate) fn verknuepfung_zeile(&mut self, ui: &mut egui::Ui, id: Id) {
        if !Modul::Haus.an(&self.programm.module) {
            return;
        }
        let Some(t) = self.projekt.bauteil_nach_id(id).cloned() else {
            return;
        };
        let liste = self.verknuepfungen();
        let name = geraet_von(&t.kennzeichen);
        let Some(g) = liste.iter().find(|g| g.kennzeichen == name) else {
            return;
        };
        let im_grundriss = self.projekt.ist_einpolig(&t);
        let plaetze = if im_grundriss {
            &g.stromlaufplan
        } else {
            &g.grundriss
        };
        let partner = verknuepfung::partner_symbol(&self.projekt, &t);
        if plaetze.is_empty() && partner.is_none() {
            return; // Verteiler: braucht kein Gegenstück
        }
        let (mut klick, mut neuer_name) = (None, None);
        ui.label(anderer_plan(im_grundriss))
            .on_hover_text("Gleiches Kennzeichen = gleiches Gerät");
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                klick = orte_zeigen(ui, plaetze);
                let klemme = partner == Some("klemme");
                if klemme || plaetze.is_empty() {
                    let text = if klemme { "+ Klemme" } else { "Einsetzen" };
                    if ui
                        .button(text)
                        .on_hover_text("Danach auf das Blatt klicken")
                        .clicked()
                    {
                        klick = Some(Klick::Einsetzen(id));
                    }
                }
                let frei = if plaetze.is_empty() {
                    verknuepfung::freie_partner(&self.projekt, &liste, &t)
                } else {
                    Vec::new()
                };
                if !frei.is_empty() {
                    ui.menu_button("Verknüpfen mit ⏷", |ui| {
                        for f in frei {
                            if ui.button(f).clicked() {
                                neuer_name = Some(f.to_string());
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Ist es das gleiche Gerät? Dann bekommt es dessen Kennzeichen");
                }
            });
            if !g.hinweise.is_empty() {
                let text = format!("⚠ {}", g.hinweise.join(", "));
                ui.colored_label(ui.visuals().warn_fg_color, text);
            }
        });
        ui.end_row();
        if let Some(n) = neuer_name {
            self.kennzeichen_text = n;
            self.kennzeichen_uebernehmen(id);
        }
        self.klick_ausfuehren(klick);
    }

    /// Eigenschaften, unter dem Kennzeichen: Heißt das Gerät im anderen Plan dann
    /// auch so? Nur zu sehen, solange dort etwas Neues steht.
    pub(crate) fn mitgehen_zeile(&mut self, ui: &mut egui::Ui, t: &ecad_core::Bauteil) {
        if self.kennzeichen_text == t.kennzeichen
            || self.projekt.umbenennen_nimmt_mit(t.id).is_empty()
        {
            return;
        }
        let plan = anderer_plan(self.projekt.ist_einpolig(t));
        let mut mit = !self.mehr.verknuepfung.nur_hier;
        ui.label("");
        ui.checkbox(&mut mit, format!("auch im {plan}"))
            .on_hover_text("Ohne Haken heißt nur dieses Teil anders. Dann sind es zwei Geräte.");
        ui.end_row();
        self.mehr.verknuepfung.nur_hier = !mit;
    }

    /// Rechtsklick-Menü: zum gleichen Gerät im anderen Plan springen.
    pub(crate) fn gegenstueck_menue(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(t) = self.projekt.bauteil_nach_id(id) else {
            return;
        };
        let im_grundriss = self.projekt.ist_einpolig(t);
        let name = geraet_von(&t.kennzeichen).to_string();
        let liste = self.verknuepfungen();
        let Some(g) = liste.iter().find(|g| g.kennzeichen == name) else {
            return;
        };
        let plaetze = if im_grundriss {
            &g.stromlaufplan
        } else {
            &g.grundriss
        };
        if let Some(p) = plaetze.first() {
            let text = format!("Zum {} ({})", anderer_plan(im_grundriss), p.ort);
            if ui.button(text).clicked() {
                self.zum_objekt(p.blatt, p.teil);
                ui.close();
            }
        }
    }
}

#[cfg(test)]
mod tests;
