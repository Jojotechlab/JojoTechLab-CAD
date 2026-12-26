//! Eigene Anschlussnummern je Bauteil: ein Symbol "schliesser" (13/14) kann am
//! Schütz auch als 23/24 stehen. Der Plan merkt sich nur die Abweichungen.

use std::collections::{BTreeMap, BTreeSet};

use super::*;

impl Bauteil {
    /// Nummer eines Pins an diesem Bauteil (eigene Nummer, sonst die vom Symbol).
    pub fn pin_nummer<'a>(&'a self, pin: &'a PinDef) -> &'a str {
        self.anschluesse
            .get(&pin.nummer)
            .map_or(pin.nummer.as_str(), String::as_str)
    }
}

impl Projekt {
    /// Eigene Anschlussnummern setzen (Pin im Symbol → Nummer am Bauteil).
    /// Fehlende Pins behalten die Nummer aus dem Symbol.
    pub fn anschluesse_setzen(
        &mut self,
        id: Id,
        nummern: &BTreeMap<String, String>,
    ) -> Result<(), Fehler> {
        let teil = self
            .bauteil_nach_id(id)
            .ok_or(Fehler::BauteilUnbekannt(id))?;
        let symbol = self
            .symbole
            .get(&teil.symbol)
            .ok_or_else(|| Fehler::SymbolUnbekannt(teil.symbol.clone()))?;
        let mut eigene = BTreeMap::new();
        let mut alle = BTreeSet::new();
        for pin in &symbol.pins {
            let nr = nummern.get(&pin.nummer).unwrap_or(&pin.nummer).trim();
            if nr.is_empty() {
                return Err(Fehler::AnschlussLeer);
            }
            if !alle.insert(nr) {
                return Err(Fehler::AnschlussDoppelt(nr.to_string()));
            }
            if nr != pin.nummer {
                eigene.insert(pin.nummer.clone(), nr.to_string());
            }
        }
        // Andere Teile des gleichen Geräts dürfen die Nummer nicht haben
        if !self.ist_unterbrechung(teil)
            && let Some(nr) = self
                .nummern_am_geraet(&teil.kennzeichen, id)
                .into_iter()
                .find(|n| alle.contains(n))
        {
            return Err(Fehler::AnschlussDoppelt(nr.to_string()));
        }
        self.bauteil_mut(id)?.anschluesse = eigene;
        Ok(())
    }

    /// Kennzeichen ändern. Sind die Nummern eines Kontakts am Ziel-Gerät schon
    /// belegt, bekommt er die nächsten freien (13/14 → 23/24).
    /// Gibt dann die neuen Nummern zurück, z. B. "23/24".
    pub fn kennzeichen_aendern_mit_nummern(
        &mut self,
        id: Id,
        neu: &str,
    ) -> Result<Option<String>, Fehler> {
        let fehler = match self.kennzeichen_aendern(id, neu) {
            Ok(()) => return Ok(None),
            Err(e) => e,
        };
        let (Fehler::KennzeichenDoppelt(_), Some(frei)) =
            (&fehler, self.freie_kontaktnummern(id, neu.trim()))
        else {
            return Err(fehler);
        };
        self.bauteil_mut(id)?.anschluesse = frei;
        self.kennzeichen_aendern(id, neu)?;
        let teil = self
            .bauteil_nach_id(id)
            .ok_or(Fehler::BauteilUnbekannt(id))?;
        Ok(Some(self.pins_von(teil).join("/")))
    }

    /// Nächste freie Kontaktnummern am Gerät `kennzeichen`: Die Zehnerstelle
    /// zählt hoch, die Einerstelle (Art des Kontakts) bleibt.
    /// `None`, wenn das Teil kein Kontakt mit zweistelligen Nummern ist.
    fn freie_kontaktnummern(&self, id: Id, kennzeichen: &str) -> Option<BTreeMap<String, String>> {
        let teil = self.bauteil_nach_id(id)?;
        let symbol = self.symbole.get(&teil.symbol)?;
        if !symbol.art.ist_kontakt() {
            return None;
        }
        let pins: Vec<u32> = symbol
            .pins
            .iter()
            .map(|p| p.nummer.parse().ok().filter(|n| (11..=99).contains(n)))
            .collect::<Option<_>>()?;
        let kleinste = pins.iter().min()? / 10;
        let belegt = self.nummern_am_geraet(kennzeichen, id);
        (1..=9).find_map(|zehner| {
            let neu: Vec<u32> = pins
                .iter()
                .map(|n| n + 10 * zehner - 10 * kleinste)
                .collect();
            let frei = neu
                .iter()
                .all(|n| *n <= 99 && !belegt.contains(n.to_string().as_str()));
            frei.then(|| {
                symbol
                    .pins
                    .iter()
                    .zip(neu)
                    .map(|(p, n)| (p.nummer.clone(), n.to_string()))
                    .filter(|(alt, neu)| alt != neu)
                    .collect()
            })
        })
    }

    /// Alle Anschlussnummern eines Geräts, ohne das Teil `ohne` und nur aus
    /// dessen Ansicht (Grundriss oder Stromlaufplan).
    fn nummern_am_geraet(&self, kennzeichen: &str, ohne: Id) -> BTreeSet<&str> {
        let teil = self.bauteil_nach_id(ohne);
        let einpolig = teil.is_some_and(|t| self.ist_einpolig(t));
        self.blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.id != ohne && t.kennzeichen == kennzeichen && !self.ist_unterbrechung(t))
            .filter(|t| self.ist_einpolig(t) == einpolig)
            .flat_map(|t| self.pins_von(t))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::zweipol;
    use super::*;

    fn schuetz() -> (Projekt, Id, Id) {
        let mut p = Projekt::neu("Test");
        let mut s = zweipol("schliesser", "K", "13", "14");
        s.art = SymbolArt::Schliesser;
        p.symbol_hinzufuegen(s).unwrap();
        let b = p.blatt_anlegen("1");
        p.bauteil_setzen(b, "schliesser", "-K1", Lage::bei(Punkt::mm(20, 20)))
            .unwrap();
        let id = p
            .bauteil_setzen(b, "schliesser", "-K2", Lage::bei(Punkt::mm(60, 20)))
            .unwrap();
        (p, b, id)
    }

    fn map(paare: &[(&str, &str)]) -> BTreeMap<String, String> {
        paare
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn eigene_nummern_gelten_ueberall() {
        let (mut p, b, id) = schuetz();
        p.anschluesse_setzen(id, &map(&[("13", "43"), ("14", " 44 ")]))
            .unwrap();
        let t = p.bauteil_nach_id(id).unwrap().clone();
        assert_eq!(p.pins_von(&t), ["43", "44"]);
        assert!(p.pin_position(&t, "43").is_some());
        assert!(p.pin_position(&t, "13").is_none());
        // Netzliste nennt die neue Nummer
        let pos = p.pin_position(&t, "43").unwrap();
        p.leitung_ziehen(b, &[pos, pos + Punkt::mm(0, -10)])
            .unwrap();
        let n = crate::netzliste(&p, b).unwrap();
        assert!(n.netz_von("-K2", "43").is_some());
        assert!(n.netz_von("-K2", "13").is_none());
        // Speichern und Laden, das andere Teil bleibt unverändert
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(text.matches("anschluesse\":{").count(), 1);
        assert_eq!(serde_json::from_str::<Projekt>(&text).unwrap(), p);
        assert!(p.pruefen().is_empty());
        // Zurück auf die Nummern vom Symbol
        p.anschluesse_setzen(id, &map(&[])).unwrap();
        assert!(p.bauteil_nach_id(id).unwrap().anschluesse.is_empty());
    }

    #[test]
    fn falsche_nummern_abgelehnt() {
        let (mut p, _, id) = schuetz();
        let vorher = p.clone();
        for (nummern, fehler) in [
            (map(&[("13", " ")]), Fehler::AnschlussLeer),
            (map(&[("13", "14")]), Fehler::AnschlussDoppelt("14".into())),
        ] {
            assert_eq!(p.anschluesse_setzen(id, &nummern), Err(fehler));
        }
        assert_eq!(p, vorher);
        // Tauschen ist erlaubt
        p.anschluesse_setzen(id, &map(&[("13", "14"), ("14", "13")]))
            .unwrap();
    }

    #[test]
    fn kontakt_bekommt_naechste_freie_nummern() {
        let (mut p, b, id) = schuetz();
        assert_eq!(
            p.kennzeichen_aendern_mit_nummern(id, "-K1"),
            Ok(Some("23/24".into()))
        );
        // Zurück auf 13/14 geht nicht: hat schon der erste Kontakt
        assert_eq!(
            p.anschluesse_setzen(id, &map(&[])),
            Err(Fehler::AnschlussDoppelt("13".into()))
        );
        let dritter = p
            .bauteil_setzen(b, "schliesser", "-K3", Lage::bei(Punkt::mm(90, 20)))
            .unwrap();
        assert_eq!(
            p.kennzeichen_aendern_mit_nummern(dritter, "-K1"),
            Ok(Some("33/34".into()))
        );
        assert!(p.pruefen().is_empty());
    }

    #[test]
    fn andere_teile_bleiben_beim_fehler() {
        let (mut p, b, _) = schuetz();
        p.symbol_hinzufuegen(zweipol("spule", "K", "A1", "A2"))
            .unwrap();
        for (k, x) in [("-K1", 120), ("-K9", 150)] {
            p.bauteil_setzen(b, "spule", k, Lage::bei(Punkt::mm(x, 20)))
                .unwrap();
        }
        let id = p.bauteil("-K9").unwrap().id;
        assert_eq!(
            p.kennzeichen_aendern_mit_nummern(id, "-K1"),
            Err(Fehler::KennzeichenDoppelt("-K1".into()))
        );
    }
}
