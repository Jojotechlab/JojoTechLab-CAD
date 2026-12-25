//! Ausgabe: alle Blätter als PDF, PNG oder DXF, auf Wunsch auf Englisch.

use std::path::{Path, PathBuf};

use super::*;
use ecad_core::blattbild::{Blattbild, Element, Senkrecht, Waagerecht, alle_blattbilder_mit};
use ecad_core::uebersetzen;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Dateityp {
    #[default]
    Pdf,
    Png,
    Dxf,
}

impl Dateityp {
    const ALLE: [Dateityp; 3] = [Dateityp::Pdf, Dateityp::Png, Dateityp::Dxf];

    fn endung(self) -> &'static str {
        match self {
            Dateityp::Pdf => "pdf",
            Dateityp::Png => "png",
            Dateityp::Dxf => "dxf",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Dateityp::Pdf => "PDF (alle Blätter in einer Datei)",
            Dateityp::Png => "PNG-Bild (eine Datei je Blatt)",
            Dateityp::Dxf => "DXF für CAD (eine Datei je Blatt)",
        }
    }
}

#[derive(Default)]
pub(crate) struct AusgabeFenster {
    pub offen: bool,
    typ: Dateityp,
    nur_dieses: bool,
    englisch: bool,
    meldung: Option<String>,
    /// Fenster "Übersetzung"
    pub worte_offen: bool,
    texte: gemerkt::Gemerkt<Vec<String>>,
    nur_offene: bool,
}

/// Dateien schreiben. PNG und DXF: je Blatt eine Datei, "plan-1.png", "plan-2.png" …
pub(crate) fn schreiben(
    bilder: &[Blattbild],
    typ: Dateityp,
    ziel: &Path,
    titel: &str,
) -> Result<String, String> {
    let ziel = ziel.with_extension(typ.endung());
    let sichern = |pfad: &Path, daten: Vec<u8>| {
        std::fs::write(pfad, daten).map_err(|e| format!("{}: {e}", pfad.display()))
    };
    if typ == Dateityp::Pdf {
        sichern(&ziel, ecad_io::pdf::pdf_erzeugen(bilder, titel))?;
        let n = bilder.len();
        return Ok(format!("PDF gespeichert: {} ({n} Blätter)", ziel.display()));
    }
    let stamm = ziel.file_stem().unwrap_or_default().to_string_lossy();
    for (i, b) in bilder.iter().enumerate() {
        let pfad = if bilder.len() == 1 {
            ziel.clone()
        } else {
            ziel.with_file_name(format!("{stamm}-{}.{}", i + 1, typ.endung()))
        };
        let daten = match typ {
            // 8 Punkte je mm = rund 200 dpi
            Dateityp::Png => ecad_io::png::malen(b, 8.0)?,
            _ => ecad_io::dxf::dxf_erzeugen(b),
        };
        sichern(&pfad, daten)?;
    }
    let ordner = ziel.parent().unwrap_or(Path::new("."));
    let (n, art) = (bilder.len(), typ.endung().to_uppercase());
    Ok(format!("{n} × {art} gespeichert in {}", ordner.display()))
}

impl ElektroCadApp {
    /// Blätter so, wie sie ausgegeben werden: ohne ausgeblendete Ebenen,
    /// dann aber mit Hinweis auf jedem Blatt.
    pub(crate) fn ausgabe_bilder(&mut self) -> Vec<Blattbild> {
        let verborgen = self.verborgen();
        let mut bilder = alle_blattbilder_mit(
            &self.projekt,
            &self.heute,
            &modul_haus::ohne_anschlussnummern,
            &verborgen,
        );
        if !self.mehr.ebenen.alle_an() {
            let text = format!(
                "Unvollständig! Ausgeblendet: {}",
                self.mehr.ebenen.ausgeblendet()
            );
            for b in &mut bilder {
                b.elemente.push(Element::Text {
                    position: (b.breite_mm / 2.0, 3.0),
                    text: text.clone(),
                    hoehe: 3.0,
                    farbe: (200, 60, 0),
                    waagerecht: Waagerecht::Mitte,
                    senkrecht: Senkrecht::Mitte,
                });
            }
        }
        bilder
    }

    /// Nach dem Ziel fragen. Vorschlag: neben dem Projekt, gleicher Name.
    fn ziel_fragen(&self, typ: Dateityp, zusatz: &str) -> Option<PathBuf> {
        let stamm = match &self.datei.pfad {
            Some(p) => p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            None => self.projekt.name.trim().to_string(),
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter(typ.endung().to_uppercase(), &[typ.endung()])
            .set_title("Exportieren")
            .set_file_name(format!("{stamm}{zusatz}.{}", typ.endung()));
        if let Some(o) = self.datei.pfad.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(o);
        }
        dialog.save_file()
    }

    /// Datei → "Als PDF exportieren …": alle Blätter in eine Datei.
    pub(crate) fn pdf_exportieren(&mut self) {
        let Some(ziel) = self.ziel_fragen(Dateityp::Pdf, "") else {
            return;
        };
        let bilder = self.ausgabe_bilder();
        let e = schreiben(&bilder, Dateityp::Pdf, &ziel, &self.projekt.name);
        self.datei.meldung = Some(e.unwrap_or_else(|f| format!("PDF-Fehler: {f}")));
    }

    /// Fertige Bilder (Etiketten, Protokolle) als PDF. `None` = abgebrochen.
    pub(crate) fn bilder_als_pdf(&self, bilder: &[Blattbild], name: &str) -> Option<String> {
        let ziel = self.ziel_fragen(Dateityp::Pdf, &format!("-{name}"))?;
        let e = schreiben(bilder, Dateityp::Pdf, &ziel, &self.projekt.name);
        Some(e.unwrap_or_else(|f| format!("Fehler: {f}")))
    }

    pub(crate) fn ausgabe_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.mehr.ausgabe.offen;
        egui::Window::new("Exportieren")
            .open(&mut offen)
            .default_width(360.0)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| self.ausgabe_zeigen(ui));
        self.mehr.ausgabe.offen = offen;
        let mut worte = self.mehr.ausgabe.worte_offen;
        egui::Window::new("Übersetzung Deutsch -> Englisch")
            .open(&mut worte)
            .default_width(520.0)
            .show(ctx, |ui| self.worte_zeigen(ui));
        self.mehr.ausgabe.worte_offen = worte;
    }

    fn ausgabe_zeigen(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.mehr.ausgabe;
        for t in Dateityp::ALLE {
            ui.radio_value(&mut a.typ, t, t.text());
        }
        ui.separator();
        ui.checkbox(&mut a.nur_dieses, "Nur dieses Blatt");
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.englisch, "Texte auf Englisch");
            if ui.button("Wörter …").clicked() {
                a.worte_offen = true;
            }
        });
        if !self.mehr.ebenen.alle_an() {
            let t = format!("Ausgeblendet: {}", self.mehr.ebenen.ausgeblendet());
            ui.colored_label(ui.visuals().warn_fg_color, t);
        }
        if ui.button("Speichern …").clicked() {
            self.ausgeben();
        }
        if let Some(m) = &self.mehr.ausgabe.meldung {
            ui.label(m);
        }
    }

    fn ausgeben(&mut self) {
        let a = &self.mehr.ausgabe;
        let (typ, nur, englisch) = (a.typ, a.nur_dieses, a.englisch);
        let zusatz = if englisch { "-en" } else { "" };
        let Some(ziel) = self.ziel_fragen(typ, zusatz) else {
            return;
        };
        let mut bilder = self.ausgabe_bilder();
        if nur && let Some(nr) = self.projekt.blatt_nummer(self.blatt) {
            bilder = bilder.into_iter().skip(nr - 1).take(1).collect();
        }
        if englisch {
            uebersetzen::bilder_uebersetzen(&mut bilder, &self.projekt.uebersetzungen);
        }
        let e = schreiben(&bilder, typ, &ziel, &self.projekt.name);
        self.mehr.ausgabe.meldung = Some(e.unwrap_or_else(|f| format!("Fehler: {f}")));
    }

    /// Wortliste: links Deutsch, rechts Englisch. Gehört zum Projekt.
    fn worte_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.weak("Grau = Vorschlag des Programms. Leer = bleibt deutsch.");
        ui.checkbox(&mut self.mehr.ausgabe.nur_offene, "Nur fehlende zeigen");
        let nummer = self.plan_nummer();
        let texte = self.mehr.ausgabe.texte.holen(nummer, || {
            let ohne = &modul_haus::ohne_anschlussnummern;
            let bilder = ecad_core::blattbild::alle_blattbilder(&self.projekt, &self.heute, ohne);
            uebersetzen::texte(&bilder)
        });
        let nur = self.mehr.ausgabe.nur_offene;
        let fehlt = |p: &Projekt, t: &str| {
            !p.uebersetzungen.contains_key(t) && uebersetzen::vorschlag(t).is_none()
        };
        let zeilen: Vec<&String> = texte
            .iter()
            .filter(|t| !nur || fehlt(&self.projekt, t))
            .collect();
        let mut neu = None;
        let mut fokus = false;
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .show(ui, |ui| {
                egui::Grid::new("worte")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        for t in zeilen {
                            ui.label(t);
                            let alt = self.projekt.uebersetzungen.get(t);
                            let mut wort = alt.cloned().unwrap_or_default();
                            let feld = egui::TextEdit::singleline(&mut wort)
                                .id_salt(t)
                                .hint_text(uebersetzen::vorschlag(t).unwrap_or(""))
                                .desired_width(260.0);
                            let r = ui.add(feld);
                            fokus |= r.gained_focus();
                            if r.changed() {
                                neu = Some((t.clone(), wort));
                            }
                            ui.end_row();
                        }
                    });
            });
        if fokus {
            self.verlauf.merken(&self.projekt);
        }
        if let Some((t, wort)) = neu {
            if wort.is_empty() {
                self.projekt.uebersetzungen.remove(&t);
            } else {
                self.projekt.uebersetzungen.insert(t, wort);
            }
            self.geaendert = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schreibt_alle_drei_arten() {
        let ordner = std::env::temp_dir().join(format!("ecad-ausgabe-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let mut app = ElektroCadApp::neu();
        let bilder = app.ausgabe_bilder();
        for t in Dateityp::ALLE {
            schreiben(&bilder[..2], t, &ordner.join("plan"), "Test").unwrap();
        }
        for f in [
            "plan.pdf",
            "plan-1.png",
            "plan-2.png",
            "plan-1.dxf",
            "plan-2.dxf",
        ] {
            assert!(ordner.join(f).metadata().unwrap().len() > 100, "{f}");
        }
        std::fs::remove_dir_all(ordner).unwrap();
    }

    #[test]
    fn ausgeblendete_ebenen_stehen_auf_dem_blatt() {
        let mut app = ElektroCadApp::neu();
        app.mehr.ebenen.beschriftung = false;
        let bilder = app.ausgabe_bilder();
        let hinweis = |b: &Blattbild| {
            b.elemente
                .iter()
                .any(|e| matches!(e, Element::Text { text, .. } if text.starts_with("Unvollst")))
        };
        assert!(bilder.iter().all(hinweis));
    }
}
