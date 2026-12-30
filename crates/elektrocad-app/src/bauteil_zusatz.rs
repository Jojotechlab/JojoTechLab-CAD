//! Eigenschaften eines Bauteils, Teil 2: Funktion, Typenschild, Einstellwert,
//! SPS-Adresse, Fotos und Datenblätter.

use std::path::{Path, PathBuf};

use super::*;
use ecad_core::WERT;
use modul_schrank::motorschutz::{self, EINSTELLUNG, TYPENSCHILD, Zuordnung};
use modul_schrank::sps::BYTE;

#[derive(Default)]
pub(crate) struct BauteilZusatz {
    motoren: gemerkt::Gemerkt<Vec<Zuordnung>>,
    meldung: Option<String>,
}

/// Nur solche Dateien öffnen: Ein Plan aus fremder Hand darf kein Programm starten.
const ERLAUBT: [&str; 9] = [
    "pdf", "png", "jpg", "jpeg", "webp", "gif", "bmp", "txt", "csv",
];

fn erlaubt(p: &Path) -> bool {
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase());
    e.is_some_and(|e| ERLAUBT.contains(&e.as_str()))
}

/// Pfad im Plan: neben dem Plan kurz (mit "/"), sonst ganz. So klappt es auch,
/// wenn der Ordner umzieht.
fn kurz(datei: &Path, plan: Option<&Path>) -> String {
    let neben = plan
        .and_then(Path::parent)
        .and_then(|o| datei.strip_prefix(o).ok());
    match neben {
        Some(r) => {
            let teile: Vec<_> = r.iter().map(|t| t.to_string_lossy()).collect();
            teile.join("/")
        }
        None => datei.display().to_string(),
    }
}

/// Pfad als Adresse für das Standard-Programm. Sonderzeichen werden kodiert.
fn adresse(p: &Path) -> String {
    use std::fmt::Write as _;
    let mut t = String::from("file://");
    let pfad = p.to_string_lossy().replace('\\', "/");
    if !pfad.starts_with('/') {
        t.push('/');
    }
    for b in pfad.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' | b':' => {
                t.push(b as char);
            }
            _ => drop(write!(t, "%{b:02X}")),
        }
    }
    t
}

/// Textfeld für eine Angabe im Plan. Dort steht der Text ohne Leerzeichen am Rand.
/// Beim Tippen muss das letzte Leerzeichen trotzdem stehen bleiben, sonst wird aus
/// "10 µF" immer "10µF". Darum merkt sich das Feld, was getippt wurde.
fn tippfeld(
    ui: &mut egui::Ui,
    name: impl std::hash::Hash,
    inhalt: &str,
    beispiel: &str,
    breite: Option<f32>,
) -> (egui::Response, Option<String>) {
    let id = ui.id().with(("tippfeld", name));
    let getippt: Option<String> = ui.data(|d| d.get_temp(id));
    // Nur solange es noch der gleiche Text ist (nicht nach Rückgängig)
    let mut text = getippt
        .filter(|t| t.trim() == inhalt.trim())
        .unwrap_or_else(|| inhalt.to_string());
    let mut feld = egui::TextEdit::singleline(&mut text)
        .id(id)
        .hint_text(beispiel);
    if let Some(b) = breite {
        feld = feld.desired_width(b);
    }
    let f = ui.add(feld);
    let neu = f.changed().then(|| {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
        text
    });
    (f, neu)
}

impl ElektroCadApp {
    /// Rechtsklick-Menü, oben: was ist das für ein Bauteil?
    pub(crate) fn bauteil_info(&self, ui: &mut egui::Ui, t: Treffer) {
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

    pub(crate) fn bauteil_zusatz(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(t) = self.projekt.bauteil_nach_id(id).cloned() else {
            return;
        };
        // (Name der Angabe, Anzeige, Beispiel)
        let mut felder: Vec<(&str, &str, &str)> = Vec::new();
        if self.projekt.hat_wert(&t) {
            felder.push((WERT, "Wert", "z. B. 1k oder B16"));
        }
        if motorschutz::ist_motor(&t.symbol) {
            felder.extend(TYPENSCHILD.map(|(name, anzeige)| (name, anzeige, "")));
        }
        if motorschutz::ist_schutz(&t.symbol) {
            felder.push((EINSTELLUNG, "Eingestellt A", ""));
        }
        if t.symbol.starts_with("sps_") {
            felder.push((BYTE, "Byte-Adresse", ""));
        }
        let mut neu: Option<(&str, String)> = None;
        let mut fokus = false;
        egui::Grid::new(("zusatz", id))
            .num_columns(2)
            .show(ui, |ui| {
                let mut zeile = |name, anzeige: &str, inhalt: &str, beispiel, breite| {
                    ui.label(anzeige);
                    let (f, text) = tippfeld(ui, (id, name), inhalt, beispiel, breite);
                    fokus |= f.gained_focus();
                    if let Some(text) = text {
                        neu = Some((name, text));
                    }
                    ui.end_row();
                };
                let funktion = t.funktion.as_deref().unwrap_or("");
                zeile("", "Funktion", funktion, "z. B. Pumpe Ein", None);
                for (name, anzeige, beispiel) in felder {
                    let breite = if beispiel.is_empty() { 80.0 } else { 130.0 };
                    let inhalt = t.daten.get(name).map_or("", |w| w);
                    zeile(name, anzeige, inhalt, beispiel, Some(breite));
                }
            });
        if fokus {
            // Ein Rückgängig-Schritt je Feld, nicht je Buchstabe
            self.verlauf.merken(&self.projekt);
        }
        if let Some((name, text)) = neu {
            let ok = if name.is_empty() {
                self.projekt.funktion_setzen(id, &text)
            } else {
                self.projekt.daten_setzen(id, name, &text)
            };
            self.geaendert |= ok.is_ok();
        }
        if motorschutz::ist_schutz(&t.symbol) {
            self.einstell_vorschlag(ui, id, &t);
        }
        self.andere_teile(ui, id, &t.kennzeichen);
        self.anhaenge(ui, id, &t);
    }

    /// Gleiches Gerät an anderer Stelle (Spule, Kontakte …): Klick springt hin.
    fn andere_teile(&mut self, ui: &mut egui::Ui, id: Id, kennzeichen: &str) {
        let mut ziel = None;
        let haus = Modul::Haus.an(&self.programm.module);
        let teil = self.projekt.bauteil_nach_id(id);
        let einpolig = teil.is_some_and(|t| self.projekt.ist_einpolig(t));
        let teile: Vec<_> = self
            .projekt
            .blaetter
            .iter()
            .enumerate()
            .flat_map(|(i, b)| b.bauteile.iter().map(move |t| (i + 1, b.id, t)))
            .filter(|(_, _, t)| t.id != id && t.kennzeichen == kennzeichen)
            // Grundriss <-> Stromlaufplan hat oben eine eigene Zeile
            .filter(|(_, _, t)| !haus || self.projekt.ist_einpolig(t) == einpolig)
            .collect();
        if teile.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Gehört dazu:");
            for (nr, blatt, t) in teile {
                if ui.link(format!("Blatt {nr} ({})", t.symbol)).clicked() {
                    ziel = Some((blatt, t.id));
                }
            }
        });
        if let Some((blatt, t)) = ziel {
            self.zum_objekt(blatt, t);
        }
    }

    /// ⚠ Vorschlag aus dem Typenschild des Motors dahinter.
    fn einstell_vorschlag(&mut self, ui: &mut egui::Ui, id: Id, t: &ecad_core::Bauteil) {
        let nummer = self.plan_nummer();
        let liste = self.mehr.zusatz.motoren.holen(nummer, || {
            self.netz_speicher.aktualisieren(&self.projekt);
            motorschutz::zuordnen(&self.projekt, self.netz_speicher.listen())
        });
        let Some(z) = liste.iter().find(|z| z.schutz == t.kennzeichen) else {
            ui.weak("Kein Motor hinter diesem Schutzgerät gefunden.");
            return;
        };
        let Some(strom) = z.strom else {
            ui.weak(format!(
                "Motor {}: Nennstrom eintragen, dann kommt hier ein Vorschlag.",
                z.motor
            ));
            return;
        };
        let wert = strom.to_string().replace('.', ",");
        ui.horizontal(|ui| {
            ui.label(format!("Vorschlag: {wert} A (Motor {})", z.motor));
            if z.eingestellt != Some(strom) && ui.button("Eintragen").clicked() {
                self.verlauf.merken(&self.projekt);
                let ok = self.projekt.daten_setzen(id, EINSTELLUNG, &wert);
                self.geaendert |= ok.is_ok();
            }
        });
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ Vorschlag = Nennstrom vom Typenschild. Bei Stern-Dreieck mit Relais im Strang \
             0,58 × Nennstrom. Den Wert legt eine Elektrofachkraft fest.",
        );
    }

    fn anhaenge(&mut self, ui: &mut egui::Ui, id: Id, t: &ecad_core::Bauteil) {
        let mut liste = t.anhaenge.clone();
        ui.horizontal(|ui| {
            ui.label("Fotos, Datenblätter");
            if ui.small_button("+ Datei …").clicked()
                && let Some(d) = rfd::FileDialog::new()
                    .add_filter("Bild, PDF, Text", &ERLAUBT)
                    .pick_file()
            {
                let k = kurz(&d, self.datei.pfad.as_deref());
                if !liste.contains(&k) {
                    liste.push(k);
                }
            }
        });
        let mut weg = None;
        for (i, a) in liste.iter().enumerate() {
            ui.horizontal(|ui| {
                let name = a.rsplit(['/', '\\']).next().unwrap_or(a);
                if ui.link(name).on_hover_text(a).clicked() {
                    self.mehr.zusatz.meldung = self.anhang_oeffnen(ui.ctx(), a).err();
                }
                if ui
                    .small_button("x")
                    .on_hover_text("Nur aus dem Plan nehmen")
                    .clicked()
                {
                    weg = Some(i);
                }
            });
        }
        if let Some(i) = weg {
            liste.remove(i);
        }
        if let Some(m) = &self.mehr.zusatz.meldung {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
        if liste != t.anhaenge {
            self.verlauf.merken(&self.projekt);
            self.geaendert |= self.projekt.anhaenge_setzen(id, liste).is_ok();
        }
    }

    fn anhang_pfad(&self, a: &str) -> PathBuf {
        let p = PathBuf::from(a);
        let ordner = self.datei.pfad.as_deref().and_then(Path::parent);
        match ordner {
            Some(o) if p.is_relative() => o.join(p),
            _ => p,
        }
    }

    fn anhang_oeffnen(&self, ctx: &egui::Context, a: &str) -> Result<(), String> {
        let p = self.anhang_pfad(a);
        if !erlaubt(&p) {
            return Err("Diese Dateiart wird aus Sicherheit nicht geöffnet.".into());
        }
        if !p.is_file() {
            return Err(format!("Datei nicht gefunden: {}", p.display()));
        }
        ctx.open_url(egui::OpenUrl::new_tab(adresse(&p)));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leerzeichen_beim_tippen_bleibt() {
        let ctx = egui::Context::default();
        let mut wert = String::new();
        for taste in ["", "10", " ", "µ", "F"] {
            let mut eingabe = egui::RawInput::default();
            if !taste.is_empty() {
                eingabe.events.push(egui::Event::Text(taste.into()));
            }
            let _ = ctx.run(eingabe, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (f, neu) = tippfeld(ui, "wert", &wert, "", None);
                    f.request_focus();
                    if let Some(t) = neu {
                        // So macht es der Plan: ohne Leerzeichen am Rand
                        wert = t.trim().to_string();
                    }
                });
            });
        }
        assert_eq!(wert, "10 µF");
    }

    #[test]
    fn pfade_und_dateiarten() {
        let plan = Path::new("/heim/plaene/haus.json");
        let k = |d: &str| kurz(Path::new(d), Some(plan));
        assert_eq!(k("/heim/plaene/fotos/q1.jpg"), "fotos/q1.jpg");
        assert_eq!(k("/woanders/q1.jpg"), "/woanders/q1.jpg");
        assert!(erlaubt(Path::new("Datenblatt.PDF")));
        for boese in ["start.exe", "x.sh", "x.desktop", "ohne"] {
            assert!(!erlaubt(Path::new(boese)), "{boese}");
        }
        assert_eq!(adresse(Path::new("/a b/ü.pdf")), "file:///a%20b/%C3%BC.pdf");
        assert_eq!(adresse(Path::new("C:\\a\\b.pdf")), "file:///C:/a/b.pdf");
    }
}
