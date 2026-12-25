//! Live: Plan-Datei beobachten und neu laden, wenn sie von außen geändert
//! wird (z. B. von Claude über den MCP-Server `ecad-mcp`).
//!
//! ```text
//! Claude ─MCP─▶ ecad-mcp ─schreibt─▶ plan.json ◀─alle 0,5 s─ JojoTechLab CAD (lädt neu)
//! ```
//!
//! Ungespeicherte eigene Änderungen werden nie überschrieben.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use crate::ElektroCadApp;
use crate::datei::{Vorhaben, kurzname};

/// Wie oft die Datei geprüft wird.
const TAKT: Duration = Duration::from_millis(500);

/// Stand der beobachteten Datei.
#[derive(Default)]
pub struct Live {
    /// Änderungszeit beim letzten Laden/Speichern
    pub stand: Option<SystemTime>,
    /// Letzte Prüfung
    geprueft: Option<Instant>,
    /// Datei wurde geändert, aber nicht geladen (eigene Änderungen gingen vor)
    fremd: bool,
    /// Frage "Datei wurde von außen geändert" ist offen; innen: was danach kommt
    pub konflikt: Option<Option<Vorhaben>>,
    /// Schalter „MCP aus“ für diesen Plan (Sperr-Datei neben dem Plan)
    pub mcp_aus: bool,
}

impl Live {
    /// Datei ist gerade geladen oder gespeichert worden: beide Stände gleich.
    pub fn gelesen(&mut self, pfad: &Path) {
        self.stand = aenderungszeit(pfad);
        self.fremd = false;
        self.mcp_aus = ecad_format::mcp_sperre::ist_aus(pfad);
    }

    /// Steht in der Datei etwas, das wir nicht geladen haben?
    pub fn fremder_stand(&self, pfad: &Path) -> bool {
        self.fremd || (self.stand.is_some() && veraendert(self.stand, aenderungszeit(pfad)))
    }
}

/// Änderungszeit einer Datei (None = nicht lesbar).
pub fn aenderungszeit(pfad: &Path) -> Option<SystemTime> {
    std::fs::metadata(pfad).and_then(|m| m.modified()).ok()
}

/// Muss neu geladen werden? Nur wenn sich die Zeit geändert hat.
pub fn veraendert(stand: Option<SystemTime>, jetzt: Option<SystemTime>) -> bool {
    jetzt.is_some() && jetzt != stand
}

impl ElektroCadApp {
    /// Einmal pro Bild aufrufen. Prüft höchstens alle 0,5 s.
    pub(crate) fn live_pruefen(&mut self, ctx: &egui::Context) {
        let Some(pfad) = self.datei.pfad.clone() else {
            return;
        };
        // Auch ohne Mausbewegung wieder aufwachen
        ctx.request_repaint_after(TAKT);
        if self.datei.live.geprueft.is_some_and(|t| t.elapsed() < TAKT) {
            return;
        }
        self.datei.live.geprueft = Some(Instant::now());
        // Schalter kann auch von außen umgestellt werden (Sperr-Datei)
        self.datei.live.mcp_aus = ecad_format::mcp_sperre::ist_aus(&pfad);
        let jetzt = aenderungszeit(&pfad);
        if !veraendert(self.datei.live.stand, jetzt) {
            return;
        }
        if self.datei.live.mcp_aus {
            // MCP aus: nichts von außen neu laden, beim Speichern wird gefragt
            self.datei.live.stand = jetzt;
            self.datei.live.fremd = true;
            self.datei.meldung = Some(format!(
                "{} wurde von außen geändert. Nicht neu geladen, weil MCP aus ist.",
                kurzname(&pfad)
            ));
            return;
        }
        if self.datei.ungespeichert {
            // Eigene Arbeit geht vor: nur Bescheid sagen (einmal)
            self.datei.live.stand = jetzt;
            self.datei.live.fremd = true;
            self.datei.meldung = Some(format!(
                "{} wurde von außen geändert. Nicht neu geladen, weil du ungespeicherte Änderungen hast.",
                kurzname(&pfad)
            ));
            return;
        }
        // Halb geschriebene Datei: Fehler ignorieren, beim nächsten Takt nochmal
        let Ok(p) = ecad_format::laden(&pfad) else {
            return;
        };
        self.datei.live.stand = jetzt;
        self.datei.live.fremd = false;
        self.live_uebernehmen(p);
        self.datei.meldung = Some(format!("Live neu geladen: {}", kurzname(&pfad)));
    }

    /// Schalter „MCP an/aus“ in der Statuszeile. Aus = Claude darf diesen
    /// Plan nicht ändern, und der Editor lädt nichts von außen neu.
    pub(crate) fn mcp_schalter(&mut self, ui: &mut egui::Ui) {
        let Some(pfad) = self.datei.pfad.clone() else {
            ui.weak("MCP: erst speichern")
                .on_hover_text("Der MCP (Claude) arbeitet mit gespeicherten Plänen.");
            return;
        };
        let aus = self.datei.live.mcp_aus;
        let (text, tipp) = if aus {
            (
                "MCP: aus",
                "Claude kann diesen Plan nur lesen. Klicken = einschalten",
            )
        } else {
            (
                "MCP: an",
                "Claude darf diesen Plan ändern, Änderungen erscheinen live. Klicken = ausschalten",
            )
        };
        if ui
            .selectable_label(!aus, text)
            .on_hover_text(tipp)
            .clicked()
        {
            match ecad_format::mcp_sperre::setzen(&pfad, aus) {
                Ok(()) => {
                    self.datei.live.mcp_aus = !aus;
                    self.datei.meldung = Some(if aus {
                        "MCP an: Claude darf den Plan ändern.".into()
                    } else {
                        "MCP aus: Claude kann den Plan nur lesen.".into()
                    });
                }
                Err(e) => self.datei.meldung = Some(format!("MCP-Schalter: {e}")),
            }
        }
    }

    /// Fenster "Datei wurde von außen geändert": wessen Stand gilt?
    pub(crate) fn konflikt_frage(&mut self, ctx: &egui::Context) {
        let (Some(danach), Some(pfad)) = (self.datei.live.konflikt, self.datei.pfad.clone()) else {
            return;
        };
        let mut antwort = None;
        egui::Window::new("Datei wurde von außen geändert")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} hat inzwischen jemand anderes geändert (z. B. Claude).",
                    kurzname(&pfad)
                ));
                ui.label("Welcher Stand soll gelten?");
                ui.horizontal(|ui| {
                    for (i, (text, tipp)) in [
                        ("Meinen als neue Datei …", "Beide Stände behalten"),
                        ("Meinen speichern", "Änderungen von außen gehen verloren"),
                        ("Datei laden", "Deine Änderungen gehen verloren"),
                        ("Abbrechen", "Nichts tun"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if ui.button(text).on_hover_text(tipp).clicked() {
                            antwort = Some(i);
                        }
                    }
                });
            });
        let Some(antwort) = antwort else {
            return;
        };
        self.datei.live.konflikt = None;
        let fertig = match antwort {
            0 => self.speichern(true),
            1 => {
                self.datei.live.gelesen(&pfad);
                self.speichern(false)
            }
            2 => {
                self.oeffnen(&pfad);
                false
            }
            _ => false,
        };
        if fertig && let Some(v) = danach {
            self.ausfuehren(v);
            self.beenden_senden(ctx);
        }
    }

    /// Neues Projekt übernehmen, aber Blatt und Ansicht behalten.
    fn live_uebernehmen(&mut self, mut p: ecad_core::Projekt) {
        if p.blaetter.is_empty() {
            p.blatt_anlegen("Blatt 1");
        }
        let blatt = self.blatt;
        let ansicht_bleibt = self.eingepasst;
        let pfad = self.datei.pfad.clone();
        self.projekt_setzen(p, pfad);
        if self.projekt.blaetter.iter().any(|b| b.id == blatt) {
            self.blatt = blatt;
            self.neu_berechnen();
        }
        self.eingepasst = ansicht_bleibt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_bei_neuer_zeit_laden() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        let t2 = t + Duration::from_secs(1);
        assert!(!veraendert(Some(t), Some(t)));
        assert!(veraendert(Some(t), Some(t2)));
        assert!(veraendert(None, Some(t)));
        // Datei weg: nicht laden
        assert!(!veraendert(Some(t), None));
    }

    #[test]
    fn speichern_ueberschreibt_fremden_stand_nicht_still() {
        let p = std::env::temp_dir().join(format!("ecad-konflikt-{}.json", std::process::id()));
        let mut app = ElektroCadApp::neu();
        ecad_format::speichern(&app.projekt, &p).unwrap();
        app.oeffnen(&p);
        app.neues_blatt();
        // Von außen geändert (Zeit sicher anders)
        std::fs::write(&p, "fremd").unwrap();
        app.datei.live.stand = Some(SystemTime::UNIX_EPOCH);
        assert!(!app.speichern(false));
        assert!(app.datei.live.konflikt.is_some());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "fremd");
        // Bewusst überschreiben
        app.datei.live.konflikt = None;
        app.datei.live.gelesen(&p);
        assert!(app.speichern(false));
        assert_eq!(ecad_format::laden(&p).unwrap(), app.projekt);
        // Danach ist wieder Ruhe
        assert!(app.speichern(false));
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn mcp_aus_laedt_nichts_neu() {
        let p = std::env::temp_dir().join(format!("ecad-mcp-aus-{}.json", std::process::id()));
        let ctx = egui::Context::default();
        let mut app = ElektroCadApp::neu();
        ecad_format::speichern(&app.projekt, &p).unwrap();
        app.oeffnen(&p);
        let blaetter = app.projekt.blaetter.len();
        ecad_format::mcp_sperre::setzen(&p, false).unwrap();
        // Von außen ein Blatt mehr (z. B. Claude über die CLI)
        let mut fremd = app.projekt.clone();
        fremd.blatt_anlegen("Neu");
        ecad_format::speichern(&fremd, &p).unwrap();
        app.datei.live.stand = Some(SystemTime::UNIX_EPOCH);
        app.live_pruefen(&ctx);
        assert!(app.datei.live.mcp_aus);
        assert_eq!(app.projekt.blaetter.len(), blaetter);
        // Wieder an: jetzt wird geladen
        ecad_format::mcp_sperre::setzen(&p, true).unwrap();
        app.datei.live.stand = Some(SystemTime::UNIX_EPOCH);
        app.datei.live.fremd = false;
        app.datei.live.geprueft = None;
        app.live_pruefen(&ctx);
        assert!(!app.datei.live.mcp_aus);
        assert_eq!(app.projekt.blaetter.len(), blaetter + 1);
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn zeit_einer_datei() {
        let p = std::env::temp_dir().join(format!("ecad-live-{}", std::process::id()));
        std::fs::write(&p, "x").unwrap();
        assert!(aenderungszeit(&p).is_some());
        std::fs::remove_file(&p).unwrap();
        assert!(aenderungszeit(&p).is_none());
    }
}
