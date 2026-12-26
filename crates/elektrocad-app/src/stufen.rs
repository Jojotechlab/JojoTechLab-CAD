//! Stufen und Module: Was ist wann sichtbar?
//!
//! Alles steht in einer Tabelle ([`Funktion::ab_stufe`] und [`Funktion::modul`]).
//! Es werden nur Werkzeuge ausgeblendet. Der Plan selbst und alle Warnungen
//! (z. B. Kurzschluss) bleiben in jeder Stufe sichtbar.

use super::*;
use ecad_format::programm::{Module, Programm, Stufe};

/// Die drei Fach-Module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modul {
    Haus,
    Schaltschrank,
    Platine,
}

impl Modul {
    pub(crate) const ALLE: [Modul; 3] = [Modul::Haus, Modul::Schaltschrank, Modul::Platine];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Modul::Haus => "Haus",
            Modul::Schaltschrank => "Schaltschrank",
            Modul::Platine => "Platine",
        }
    }

    /// Werkzeuge, die nur in diesem Modul vorkommen.
    pub(crate) fn werkzeuge(self) -> &'static [&'static str] {
        match self {
            // Installations-Symbole kommen als Bilder-Leiste dazu (siehe modul_haus::PALETTE)
            Modul::Haus => &["Raum", "Stromkreis", "Verknüpfung"],
            Modul::Schaltschrank => &["Schütz", "Klemme", "Kabel", "Querverweis"],
            Modul::Platine => &["Footprint", "Übernahme", "Leiterbahn", "Via", "DRC"],
        }
    }

    pub(crate) fn an(self, m: &Module) -> bool {
        match self {
            Modul::Haus => m.haus,
            Modul::Schaltschrank => m.schrank,
            Modul::Platine => m.platine,
        }
    }

    /// Schalter in den Einstellungen.
    pub(crate) fn schalter(self, m: &mut Module) -> &mut bool {
        match self {
            Modul::Haus => &mut m.haus,
            Modul::Schaltschrank => &mut m.schrank,
            Modul::Platine => &mut m.platine,
        }
    }
}

/// Werkzeuge, die es in allen Modulen gibt.
pub(crate) const GRUND_WERKZEUGE: [&str; 4] = ["Auswahl", "Leitung", "Symbol", "Text"];

/// Funktionen mit eigenem Fenster oder Bereich. Alles andere (Auswahl, Leitung,
/// Symbole, Datei …) gibt es immer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Funktion {
    Bauteile,
    Kataloge,
    SymbolEditor,
    Stueckliste,
    Stromkreise,
    Betriebsmittel,
    Klemmenplan,
    Kabel,
    Leitungen,
    Querverweise,
    Aufbau,
    Footprints,
    Platine,
    Pruefen,
    KicadImport,
    Vergleich,
    Bausteine,
    Simulation,
    Sps,
    Etiketten,
    /// Grundriss und Stromlaufplan: gleiches Gerät in beiden Plänen
    Verknuepfung,
    /// Bereich "Klemmenleisten" in der linken Leiste
    Klemmenleisten,
}

impl Funktion {
    pub(crate) const ALLE: [Funktion; 22] = [
        Funktion::Bauteile,
        Funktion::Kataloge,
        Funktion::SymbolEditor,
        Funktion::Stueckliste,
        Funktion::Stromkreise,
        Funktion::Betriebsmittel,
        Funktion::Klemmenplan,
        Funktion::Kabel,
        Funktion::Leitungen,
        Funktion::Querverweise,
        Funktion::Aufbau,
        Funktion::Footprints,
        Funktion::Platine,
        Funktion::Pruefen,
        Funktion::KicadImport,
        Funktion::Vergleich,
        Funktion::Bausteine,
        Funktion::Simulation,
        Funktion::Sps,
        Funktion::Etiketten,
        Funktion::Verknuepfung,
        Funktion::Klemmenleisten,
    ];

    /// Ab dieser Stufe sichtbar.
    pub(crate) fn ab_stufe(self) -> Stufe {
        use Funktion::*;
        match self {
            // Ohne diese beiden wäre das Modul Platine leer
            Footprints | Platine => Stufe::Einsteiger,
            Bauteile | Kataloge | SymbolEditor | Stueckliste | Stromkreise | Betriebsmittel
            | Leitungen | Klemmenleisten | Bausteine | Simulation | Verknuepfung => {
                Stufe::Fortgeschritten
            }
            Klemmenplan | Kabel | Querverweise | Aufbau | Pruefen | KicadImport | Vergleich
            | Sps | Etiketten => Stufe::Profi,
        }
    }

    /// Gehört zu diesem Modul (`None` = zu allen).
    pub(crate) fn modul(self) -> Option<Modul> {
        use Funktion::*;
        match self {
            Bauteile | Kataloge | SymbolEditor | Stueckliste | Pruefen | KicadImport
            | Vergleich | Bausteine | Simulation => None,
            Stromkreise | Verknuepfung => Some(Modul::Haus),
            Betriebsmittel | Klemmenplan | Kabel | Leitungen | Querverweise | Aufbau
            | Klemmenleisten | Sps | Etiketten => Some(Modul::Schaltschrank),
            Footprints | Platine => Some(Modul::Platine),
        }
    }

    /// Funktion hinter einem Werkzeug-Knopf (`None` = Knopf gibt es immer).
    pub(crate) fn von_werkzeug(name: &str) -> Option<Funktion> {
        match name {
            "Stromkreis" => Some(Funktion::Stromkreise),
            "Verknüpfung" => Some(Funktion::Verknuepfung),
            "Kabel" => Some(Funktion::Kabel),
            "Querverweis" => Some(Funktion::Querverweise),
            "Footprint" => Some(Funktion::Footprints),
            // Platinen-Werkzeuge arbeiten im Fenster Platine
            "Übernahme" | "Leiterbahn" | "Via" | "DRC" => Some(Funktion::Platine),
            _ => None,
        }
    }

    pub(crate) fn sichtbar(self, p: &Programm) -> bool {
        p.stufe >= self.ab_stufe() && self.modul().is_none_or(|m| m.an(&p.module))
    }
}

impl ElektroCadApp {
    /// Ist die Funktion in dieser Stufe und mit diesen Modulen sichtbar?
    pub(crate) fn zeigt(&self, f: Funktion) -> bool {
        f.sichtbar(&self.programm)
    }

    /// Schalter "Fenster offen" einer Funktion.
    fn fenster_schalter(&mut self, f: Funktion) -> Option<&mut bool> {
        Some(match f {
            Funktion::Bauteile => &mut self.db_offen,
            Funktion::Kataloge => &mut self.kat.offen,
            Funktion::SymbolEditor => &mut self.sym.offen,
            Funktion::Stueckliste => &mut self.stueck.offen,
            Funktion::Stromkreise => &mut self.kreise_offen,
            Funktion::Betriebsmittel => &mut self.bmk.offen,
            Funktion::Klemmenplan => &mut self.klemmenplan.offen,
            Funktion::Kabel => &mut self.kabel.offen,
            Funktion::Leitungen => &mut self.leitungen.offen,
            Funktion::Querverweise => &mut self.querverweis_fenster.offen,
            Funktion::Aufbau => &mut self.aufbau.offen,
            Funktion::Footprints => &mut self.fp.offen,
            Funktion::Platine => &mut self.platinen.offen,
            Funktion::Pruefen => &mut self.pruefung.offen,
            Funktion::KicadImport => &mut self.import_offen,
            Funktion::Vergleich => &mut self.mehr.vergleich.offen,
            Funktion::Bausteine => &mut self.mehr.makros.offen,
            Funktion::Simulation => &mut self.mehr.simulation.offen,
            Funktion::Sps => &mut self.mehr.sps.offen,
            Funktion::Etiketten => &mut self.mehr.etiketten.offen,
            Funktion::Verknuepfung => &mut self.mehr.verknuepfung.offen,
            Funktion::Klemmenleisten => return None,
        })
    }

    /// Fenster einer Funktion öffnen.
    pub(crate) fn fenster_oeffnen(&mut self, f: Funktion) {
        if let Some(offen) = self.fenster_schalter(f) {
            *offen = true;
        }
        match f {
            Funktion::Bauteile => self.db_suchen(),
            Funktion::Kataloge => self.kataloge_laden(),
            Funktion::Pruefen => self.pruefung.veraltet(),
            Funktion::Simulation => self.abbrechen(),
            _ => {}
        }
    }

    /// Neue Stufe/Module übernehmen und alles schließen, was nicht mehr dazugehört.
    /// Inhalte gehen dabei nicht verloren, die Fenster sind nur zu.
    pub(crate) fn programm_setzen(&mut self, p: Programm) {
        self.programm = p;
        for f in Funktion::ALLE {
            if !self.zeigt(f)
                && let Some(offen) = self.fenster_schalter(f)
            {
                *offen = false;
            }
        }
        // Zu heißt auch: Tasten gehören wieder dem Plan
        self.sym.aktiv &= self.sym.offen;
        if !self.modul.an(&p.module)
            && let Some(m) = Modul::ALLE.into_iter().find(|m| m.an(&p.module))
        {
            self.modul = m;
        }
        // "Raum" gibt es nur im Haus
        if !p.module.haus && self.werkzeug == "Raum" {
            self.abbrechen();
        }
        if self.bereich == Some(seitenleiste::Bereich::Klemmen)
            && !self.zeigt(Funktion::Klemmenleisten)
        {
            self.bereich = Some(seitenleiste::Bereich::Projekt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programm(stufe: Stufe, haus: bool, schrank: bool, platine: bool) -> Programm {
        Programm {
            stufe,
            module: Module {
                haus,
                schrank,
                platine,
            },
            ..Default::default()
        }
    }

    #[test]
    fn profi_mit_allen_modulen_sieht_alles() {
        let p = Programm::default();
        assert!(Funktion::ALLE.iter().all(|f| f.sichtbar(&p)));
    }

    #[test]
    fn hoehere_stufe_nimmt_nie_etwas_weg() {
        for f in Funktion::ALLE {
            let sicht = Stufe::ALLE.map(|s| f.sichtbar(&programm(s, true, true, true)));
            assert!(sicht.is_sorted(), "{f:?}: {sicht:?}");
        }
    }

    #[test]
    fn einsteiger_sieht_keine_profi_werkzeuge() {
        let p = programm(Stufe::Einsteiger, true, true, true);
        for f in [
            Funktion::Querverweise,
            Funktion::Klemmenplan,
            Funktion::Pruefen,
            Funktion::Bauteile,
        ] {
            assert!(!f.sichtbar(&p), "{f:?}");
        }
    }

    #[test]
    fn modul_aus_blendet_seine_funktionen_aus() {
        let p = programm(Stufe::Profi, true, false, false);
        assert!(Funktion::Stromkreise.sichtbar(&p));
        assert!(Funktion::Stueckliste.sichtbar(&p));
        assert!(!Funktion::Klemmenplan.sichtbar(&p));
        assert!(!Funktion::Platine.sichtbar(&p));
    }

    #[test]
    fn umschalten_schliesst_fenster_und_wechselt_modul() {
        let mut app = ElektroCadApp::neu();
        app.fenster_oeffnen(Funktion::Klemmenplan);
        app.fenster_oeffnen(Funktion::Stueckliste);
        app.bereich = Some(seitenleiste::Bereich::Klemmen);
        let plan = app.projekt.clone();
        app.programm_setzen(programm(Stufe::Fortgeschritten, true, false, true));
        assert!(!app.klemmenplan.offen);
        assert!(app.stueck.offen, "gehört weiter dazu");
        assert_eq!(app.modul, Modul::Haus);
        assert_eq!(app.bereich, Some(seitenleiste::Bereich::Projekt));
        assert_eq!(app.projekt, plan, "der Plan bleibt unverändert");
        app.werkzeug = "Raum";
        app.programm_setzen(programm(Stufe::Profi, false, true, false));
        assert_eq!(app.werkzeug, "Auswahl");
    }

    #[test]
    fn kurzschluss_warnung_bleibt_in_jeder_stufe() {
        let mut app = ElektroCadApp::neu();
        app.neu_berechnen();
        let (v, h) = (app.verbund_befunde.len(), app.haus_befunde.len());
        app.programm_setzen(programm(Stufe::Einsteiger, false, false, true));
        app.neu_berechnen();
        assert_eq!((app.verbund_befunde.len(), app.haus_befunde.len()), (v, h));
    }
}
