//! Alles neu berechnen, was aus dem Plan folgt: Netze, Prüfungen, Klemmen,
//! Querverweise.
//!
//! ```text
//!  Plan geändert    ──▶ ganzes Projekt + gezeigtes Blatt
//!  Blatt gewechselt ──▶ nur das gezeigte Blatt
//! ```

use std::collections::HashMap;

use ecad_core::geraete::{Geraete, KontaktEintrag, klemmenleisten_mit};
use ecad_core::netze::{potenzial_blaetter, viele_teile};
use ecad_core::schnell::beide;
use ecad_core::{Blattformat, Id, Projekt, Stromkreis, SymbolArt, schienen_verweise};

/// Wovon die Auswertungen für das ganze Projekt abhängen: Stand der Blätter,
/// Blattformat (für Adressen wie "2.C3") und Stromkreise.
pub(crate) type Stand = (u64, Blattformat, Vec<Stromkreis>);

/// Texte an den Teilen eines Blatts: Kontaktspiegel und Querverweise.
#[derive(Default)]
struct Verweise {
    spiegel: HashMap<Id, Vec<KontaktEintrag>>,
    angezeigt: HashMap<Id, String>,
    auto: HashMap<Id, String>,
}

impl Verweise {
    fn neu(projekt: &Projekt, blatt: Id) -> Verweise {
        let mut v = Verweise::default();
        let art = |symbol: &str| projekt.symbole.get(symbol).map(|s| s.art);
        let teile = projekt.blatt(blatt).map(|b| b.bauteile.as_slice());
        let geraete = Geraete::neu(projekt);
        for teil in teile.unwrap_or_default() {
            let art = art(&teil.symbol).unwrap_or_default();
            if art == SymbolArt::Spule {
                let k = geraete.kontaktspiegel(teil.id);
                v.spiegel.insert(teil.id, k);
            }
            // Kontakte und Unterbrechungen immer, andere Teile nur mit Verweis
            // (gleiches Gerät im Grundriss oder Stromlaufplan)
            let immer = art.ist_kontakt() || art == SymbolArt::Unterbrechung;
            let auto = geraete.querverweis_auto(teil.id);
            if immer || auto.is_some() || teil.verweis.is_some() {
                v.angezeigt.insert(teil.id, geraete.querverweis(teil.id));
                v.auto.insert(teil.id, auto.unwrap_or_else(|| "–".into()));
            }
        }
        v
    }
}

impl super::ElektroCadApp {
    /// Nach einer Änderung am Plan: alles neu berechnen.
    pub(crate) fn neu_berechnen(&mut self) {
        self.berechnen(true);
    }

    /// Nach einem Blattwechsel. Prüfungen für das ganze Projekt bleiben stehen,
    /// wenn sich am Plan nichts geändert hat (wird am Inhalt geprüft).
    pub(crate) fn nach_blattwechsel_berechnen(&mut self) {
        self.berechnen(false);
    }

    /// Nummer des Plans zum Merken von Ergebnissen (`Gemerkt`): neue Nummer nach
    /// jeder Änderung. `None`, solange eine Änderung noch nicht berechnet ist.
    pub(crate) fn plan_nummer(&self) -> Option<u64> {
        (!self.geaendert).then_some(self.plan_nr)
    }

    fn berechnen(&mut self, geaendert: bool) {
        // Jede Änderung am Modell muss später gespeichert werden
        if self.geaendert {
            self.datei.ungespeichert = true;
            self.pruefung.veraltet();
        }
        self.netz_speicher.aktualisieren(&self.projekt);
        let stand = Some((
            self.netz_speicher.stand(),
            self.projekt.blattformat,
            self.projekt.stromkreise.clone(),
        ));
        let alles = geaendert || self.geaendert || self.berechnet != stand;
        let netze = self.netz_speicher.listen();
        let (projekt, blatt) = (&self.projekt, self.blatt);
        let aktuell = projekt.blatt_nummer(blatt).map(|n| n - 1);
        self.netze = aktuell.map(|i| netze[i].clone()).unwrap_or_default();
        let gross = viele_teile(projekt);
        let v = if alles {
            // Große Pläne: drei Gruppen gleichzeitig auf mehreren Kernen
            let pruefen = || {
                let verbund = ecad_core::verbund::pruefen_mit(projekt, netze);
                let haus = modul_haus::pruefregeln::pruefen_mit(projekt, netze);
                (verbund, haus, potenzial_blaetter(netze))
            };
            let klemmen = || klemmenleisten_mit(projekt, netze);
            let verweise = || Verweise::neu(projekt, blatt);
            let (geprueft, (klemmen, v)) =
                beide(gross, pruefen, || beide(gross, klemmen, verweise));
            (
                self.verbund_befunde,
                self.haus_befunde,
                self.potenzial_blaetter,
            ) = geprueft;
            self.klemmen = klemmen;
            v
        } else {
            Verweise::neu(projekt, blatt)
        };
        self.spiegel = v.spiegel;
        self.querverweise = v.angezeigt;
        self.querverweise_auto = v.auto;
        self.verweise = schienen_verweise(&self.projekt, self.blatt);
        self.ueberlappungen = self.leitungs_ueberlappungen();
        self.verbindungspunkte =
            ecad_core::verzweigung::verbindungspunkte(&self.projekt, self.blatt);
        self.berechnet = stand;
        self.plan_nr += 1;
        self.geaendert = false;
    }
}

#[cfg(test)]
mod tests {
    use super::super::ElektroCadApp;
    use ecad_core::{Id, Laenge, Punkt};

    /// Zwischen Schienen auf Blatt 1 einen Kurzschluss legen.
    fn kurzschluss(app: &mut ElektroCadApp) -> Id {
        let b = app.projekt.blaetter[0].id;
        let s = &app.projekt.blaetter[0].schienen;
        let y = |n: &str| s.iter().find(|s| s.potenzial == n).unwrap().y;
        let x = Laenge::mm(200);
        let punkte = [Punkt::neu(x, y("L1")), Punkt::neu(x, y("N"))];
        app.projekt.leitung_ziehen(b, &punkte).unwrap()
    }

    fn kurz(app: &ElektroCadApp) -> bool {
        app.verbund_befunde.iter().any(|b| b.kurzschluss)
    }

    #[test]
    fn blattwechsel_uebersieht_keine_aenderung() {
        let mut app = ElektroCadApp::neu();
        let (b1, b2) = (app.projekt.blaetter[0].id, app.projekt.blaetter[1].id);
        assert!(!kurz(&app));
        // Änderung ohne Hinweis "geändert": der Wechsel muss sie trotzdem finden
        let l = kurzschluss(&mut app);
        app.blatt_wechseln(b2);
        assert!(kurz(&app));
        // Ein Fenster hat den Netz-Speicher schon vorher aufgefrischt
        app.projekt.leitung_loeschen(l).unwrap();
        app.netz_speicher.aktualisieren(&app.projekt);
        app.blatt_wechseln(b1);
        assert!(!kurz(&app));
    }

    #[test]
    fn blattwechsel_zeigt_dasselbe_wie_alles_neu() {
        let mut app = ElektroCadApp::neu();
        let ids: Vec<Id> = app.projekt.blaetter.iter().map(|b| b.id).collect();
        for id in ids {
            app.blatt_wechseln(id);
            let stand = |a: &ElektroCadApp| {
                let mut v: Vec<_> = a.querverweise.clone().into_iter().collect();
                v.sort();
                let mut s: Vec<_> = a.spiegel.clone().into_iter().collect();
                s.sort_by_key(|(id, _)| *id);
                (a.netze.clone(), a.klemmen.clone(), v, s)
            };
            let wechsel = stand(&app);
            app.neu_berechnen();
            assert_eq!(wechsel, stand(&app));
        }
    }
}
