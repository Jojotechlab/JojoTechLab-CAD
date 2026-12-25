//! Fenster "SPS E/A-Liste" und Fenster "Etiketten".

use super::*;
use modul_schrank::etiketten::{self, Art as EtikettArt};
use modul_schrank::sps::{self, EaZeile};

type EaListe = (Vec<EaZeile>, Vec<String>);

#[derive(Default)]
pub(crate) struct SpsFenster {
    pub offen: bool,
    nur_belegte: bool,
    liste: gemerkt::Gemerkt<EaListe>,
    tabelle: tabelle::Tabelle,
    meldung: Option<String>,
}

pub(crate) struct EtikettenFenster {
    pub offen: bool,
    art: EtikettArt,
    breite: f64,
    hoehe: f64,
    meldung: Option<String>,
}

impl Default for EtikettenFenster {
    fn default() -> Self {
        let art = EtikettArt::ALLE[0];
        let (breite, hoehe) = art.groesse();
        EtikettenFenster {
            offen: false,
            art,
            breite,
            hoehe,
            meldung: None,
        }
    }
}

impl ElektroCadApp {
    pub(crate) fn sps_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.mehr.sps.offen;
        egui::Window::new("SPS: Ein- und Ausgänge")
            .open(&mut offen)
            .default_width(640.0)
            .show(ctx, |ui| self.sps_zeigen(ui));
        self.mehr.sps.offen = offen;
    }

    pub(crate) fn ea_liste(&mut self) -> std::rc::Rc<EaListe> {
        let nummer = self.plan_nummer();
        self.mehr.sps.liste.holen(nummer, || {
            self.netz_speicher.aktualisieren(&self.projekt);
            sps::ea_liste(&self.projekt, self.netz_speicher.listen())
        })
    }

    fn sps_zeigen(&mut self, ui: &mut egui::Ui) {
        let liste = self.ea_liste();
        let (alle, hinweise) = &*liste;
        if alle.is_empty() {
            ui.label("Noch keine SPS im Plan.");
            ui.weak("Symbole in der Leiste Steuerung: SPS-Eingänge, SPS-Ausgänge, Kleinsteuerung.");
            return;
        }
        for h in hinweise {
            ui.colored_label(ui.visuals().warn_fg_color, h);
        }
        ui.checkbox(&mut self.mehr.sps.nur_belegte, "Nur belegte zeigen");
        let nur = self.mehr.sps.nur_belegte;
        let zeilen: Vec<&EaZeile> = alle.iter().filter(|z| !nur || z.belegt()).collect();
        let mut ziel = None;
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .show(ui, |ui| {
                let kopf = ["Adresse", "Art", "Anschluss", "Geräte", "Funktion", "Blatt"];
                let zelle = |ui: &mut egui::Ui, z: usize, s: usize| {
                    let e = zeilen[z];
                    match s {
                        0 => drop(ui.monospace(&e.adresse)),
                        1 => drop(ui.label(if e.eingang { "Eingang" } else { "Ausgang" })),
                        2 => drop(ui.label(&e.anschluss)),
                        3 => drop(ui.label(e.geraete.join(", "))),
                        4 => drop(ui.label(&e.funktion)),
                        _ => {
                            if ui.link(e.blatt.to_string()).clicked() {
                                ziel = Some((e.blatt, e.bauteil));
                            }
                        }
                    }
                };
                self.mehr.sps.tabelle.zeigen(ui, &kopf, zeilen.len(), zelle);
            });
        ui.horizontal(|ui| {
            if ui.button("Als CSV speichern").clicked() {
                let text = sps::als_csv(alle);
                self.mehr.sps.meldung = Some(self.text_speichern("ea-liste", &text));
            }
            if let Some(m) = &self.mehr.sps.meldung {
                ui.label(m);
            }
        });
        ui.weak("Byte-Adresse und Funktion: Bauteil anklicken, rechts in den Eigenschaften.");
        if let Some((nr, id)) = ziel
            && let Some(b) = self.projekt.blaetter.get(nr.wrapping_sub(1)).map(|b| b.id)
        {
            self.zum_objekt(b, id);
        }
    }

    pub(crate) fn etiketten_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.mehr.etiketten.offen;
        egui::Window::new("Etiketten")
            .open(&mut offen)
            .default_width(380.0)
            .show(ctx, |ui| self.etiketten_zeigen(ui));
        self.mehr.etiketten.offen = offen;
    }

    fn etiketten_zeigen(&mut self, ui: &mut egui::Ui) {
        let e = &mut self.mehr.etiketten;
        ui.horizontal(|ui| {
            for a in EtikettArt::ALLE {
                if ui.selectable_value(&mut e.art, a, a.name()).clicked() {
                    (e.breite, e.hoehe) = a.groesse();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Größe");
            let mm = |w| {
                egui::DragValue::new(w)
                    .range(4.0..=100.0)
                    .speed(0.5)
                    .suffix(" mm")
            };
            ui.add(mm(&mut e.breite));
            ui.label("×");
            ui.add(mm(&mut e.hoehe));
        });
        let texte = etiketten::texte(&self.projekt, e.art);
        ui.strong(format!("{} Etiketten", texte.len()));
        egui::ScrollArea::vertical()
            .max_height(220.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for t in &texte {
                        let _ = ui.add(egui::Button::new(t).sense(Sense::hover()));
                    }
                });
            });
        let (b, h) = (e.breite, e.hoehe);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!texte.is_empty(), egui::Button::new("PDF (A4) …"))
                .clicked()
            {
                let bilder = etiketten::boegen(&texte, b, h);
                self.mehr.etiketten.meldung = self.bilder_als_pdf(&bilder, "etiketten");
            }
            if ui
                .add_enabled(!texte.is_empty(), egui::Button::new("CSV"))
                .on_hover_text("Für Etikettendrucker")
                .clicked()
            {
                let text = etiketten::als_csv(&texte);
                self.mehr.etiketten.meldung = Some(self.text_speichern("etiketten", &text));
            }
        });
        if let Some(m) = &self.mehr.etiketten.meldung {
            ui.label(m);
        }
        ui.weak("PDF mit 100 % drucken (nicht „an Seite anpassen“), dann stimmen die Maße.");
    }
}
