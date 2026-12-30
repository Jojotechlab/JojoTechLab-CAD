//! Bauteile und Leitungen bearbeiten. Leitungen wandern beim Verschieben/Drehen mit.

use super::*;

/// Name der Angabe „Wert“ in `Bauteil::daten`.
pub const WERT: &str = "wert";

impl Bauteil {
    /// Wert am Bauteil, z. B. "1k" oder "B16". Steht unter dem Kennzeichen.
    pub fn wert(&self) -> Option<&str> {
        let w = self.daten.get(WERT).map(|w| w.trim());
        w.filter(|w| !w.is_empty())
    }
}

impl Projekt {
    /// Pin-Nummern eines Bauteils (leer, wenn das Symbol fehlt).
    pub fn pins_von<'a>(&'a self, teil: &'a Bauteil) -> Vec<&'a str> {
        self.symbole
            .get(&teil.symbol)
            .map(|s| s.pins.iter().map(|p| teil.pin_nummer(p)).collect())
            .unwrap_or_default()
    }

    /// Angabe an einem Bauteil setzen, z. B. "strom" → "4,9". Leer = löschen.
    pub fn daten_setzen(&mut self, id: Id, name: &str, wert: &str) -> Result<(), Fehler> {
        let t = self.bauteil_mut(id)?;
        if wert.trim().is_empty() {
            t.daten.remove(name);
        } else {
            t.daten.insert(name.to_string(), wert.trim().to_string());
        }
        Ok(())
    }

    /// Kann das Bauteil einen Wert haben? Klemmen und Unterbrechungspunkte nicht.
    pub fn hat_wert(&self, teil: &Bauteil) -> bool {
        let art = self.symbole.get(&teil.symbol).map(|s| s.art);
        !matches!(art, Some(SymbolArt::Klemme | SymbolArt::Unterbrechung))
    }

    /// Wert eines Geräts setzen, z. B. "1k" (leer = löschen). Hat das Gerät mehrere
    /// Teile: dort, wo schon ein Wert steht, sonst an der Spule, sonst am ersten Teil.
    pub fn geraet_wert_setzen(&mut self, kennzeichen: &str, wert: &str) -> Result<(), Fehler> {
        let alle = self.blaetter.iter().flat_map(|b| &b.bauteile);
        let teile: Vec<&Bauteil> = alle.filter(|t| t.kennzeichen == kennzeichen).collect();
        let spule = |t: &Bauteil| {
            let symbol = self.symbole.get(&t.symbol);
            symbol.is_some_and(|s| s.art == SymbolArt::Spule)
        };
        let teil = teile
            .iter()
            .find(|t| t.wert().is_some())
            .or_else(|| teile.iter().find(|t| spule(t)))
            .or(teile.first())
            .ok_or_else(|| Fehler::GeraetUnbekannt(kennzeichen.to_string()))?;
        if !self.hat_wert(teil) {
            return Err(Fehler::OhneWert(kennzeichen.to_string()));
        }
        self.daten_setzen(teil.id, WERT, wert)
    }

    /// Fotos und Datenblätter eines Bauteils (ganze Liste).
    pub fn anhaenge_setzen(&mut self, id: Id, liste: Vec<String>) -> Result<(), Fehler> {
        self.bauteil_mut(id)?.anhaenge = liste;
        Ok(())
    }

    /// Querverweis von Hand setzen. `None` oder leer = automatisch, "-" = ausblenden.
    pub fn querverweis_setzen(&mut self, id: Id, text: Option<String>) -> Result<(), Fehler> {
        let text = text.filter(|t| !t.trim().is_empty());
        self.bauteil_mut(id)?.verweis = text;
        Ok(())
    }

    /// Ist das Bauteil ein Unterbrechungspunkt?
    pub fn ist_unterbrechung(&self, teil: &Bauteil) -> bool {
        self.symbole
            .get(&teil.symbol)
            .is_some_and(|s| s.art == SymbolArt::Unterbrechung)
    }

    /// Nächster freier Name für einen Unterbrechungspunkt: "U1", "U2" …
    pub fn naechste_unterbrechung(&self) -> String {
        let vergeben: std::collections::BTreeSet<&str> = self
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| self.ist_unterbrechung(t))
            .map(|t| t.kennzeichen.as_str())
            .collect();
        (1..)
            .map(|n| format!("U{n}"))
            .find(|k| !vergeben.contains(k.as_str()))
            .expect("es gibt immer eine freie Nummer")
    }

    /// Ist ein Pin dieses Kennzeichens schon vergeben? Ein Gerät (z. B. Schütz -K1)
    /// darf mehrere Teile haben (Spule A1/A2, Kontakt 13/14), aber jeder
    /// Anschluss darf nur einmal vorkommen. Grundriss (einpolig) und Stromlaufplan
    /// zählen getrennt.
    fn anschluss_belegt(&self, kennzeichen: &str, einpolig: bool, pins: &[&str]) -> bool {
        self.blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.kennzeichen == kennzeichen && !self.ist_unterbrechung(t))
            .filter(|t| self.ist_einpolig(t) == einpolig)
            .any(|t| self.pins_von(t).iter().any(|p| pins.contains(p)))
    }

    /// Bauteil nach Kennzeichen suchen (projektweit, erstes Teil).
    pub fn bauteil(&self, kennzeichen: &str) -> Option<&Bauteil> {
        self.blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .find(|t| t.kennzeichen == kennzeichen)
    }

    /// Symbol auf ein Blatt setzen. Gleiches Kennzeichen ist erlaubt (Geräteteile),
    /// solange sich die Anschlüsse nicht überschneiden. Steht das Gerät schon in der
    /// anderen Ansicht (Grundriss oder Stromlaufplan), gilt dessen Stromkreis.
    pub fn bauteil_setzen(
        &mut self,
        blatt: Id,
        symbol: &str,
        kennzeichen: impl Into<String>,
        lage: Lage,
    ) -> Result<Id, Fehler> {
        let kennzeichen = kennzeichen.into();
        if !self.symbole.contains_key(symbol) {
            return Err(Fehler::SymbolUnbekannt(symbol.to_string()));
        }
        let pins: Vec<&str> = self.symbole[symbol]
            .pins
            .iter()
            .map(|p| p.nummer.as_str())
            .collect();
        // Unterbrechungspunkte dürfen ihren Namen mehrfach haben
        let mehrfach = self.symbole[symbol].art == SymbolArt::Unterbrechung;
        let einpolig = self.symbole[symbol].einpolig;
        if !mehrfach && self.anschluss_belegt(&kennzeichen, einpolig, &pins) {
            return Err(Fehler::KennzeichenDoppelt(kennzeichen));
        }
        self.blatt_mut(blatt)?;
        let id = self.neue_id();
        self.blatt_mut(blatt)?.bauteile.push(Bauteil {
            id,
            kennzeichen,
            symbol: symbol.to_string(),
            lage,
            verweis: None,
            artikel: None,
            stromkreis: None,
            funktion: None,
            daten: Default::default(),
            anhaenge: Vec::new(),
            anschluesse: Default::default(),
        });
        self.stromkreis_angleichen(id);
        Ok(id)
    }

    /// Leitung ziehen. Doppelte Punkte direkt hintereinander werden entfernt.
    pub fn leitung_ziehen(&mut self, blatt: Id, punkte: &[Punkt]) -> Result<Id, Fehler> {
        let mut punkte = punkte.to_vec();
        punkte.dedup();
        if punkte.len() < 2 {
            return Err(Fehler::LeitungZuKurz);
        }
        self.blatt_mut(blatt)?;
        let id = self.neue_id();
        self.blatt_mut(blatt)?.leitungen.push(Leitung {
            id,
            punkte,
            nummer: String::new(),
            querschnitt: String::new(),
            farbe: String::new(),
        });
        Ok(id)
    }

    /// Bauteil nach Id suchen (projektweit).
    pub fn bauteil_nach_id(&self, id: Id) -> Option<&Bauteil> {
        self.blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .find(|t| t.id == id)
    }

    /// Bauteil löschen.
    pub fn bauteil_loeschen(&mut self, id: Id) -> Result<(), Fehler> {
        for b in &mut self.blaetter {
            if let Some(i) = b.bauteile.iter().position(|t| t.id == id) {
                b.bauteile.remove(i);
                return Ok(());
            }
        }
        Err(Fehler::BauteilUnbekannt(id))
    }

    /// Leitung löschen.
    pub fn leitung_loeschen(&mut self, id: Id) -> Result<(), Fehler> {
        for b in &mut self.blaetter {
            if let Some(i) = b.leitungen.iter().position(|l| l.id == id) {
                b.leitungen.remove(i);
                return Ok(());
            }
        }
        Err(Fehler::LeitungUnbekannt(id))
    }

    /// Leitung (auf irgendeinem Blatt) zum Ändern holen, z. B. Nummer oder Farbe.
    pub fn leitung_mut(&mut self, id: Id) -> Result<&mut Leitung, Fehler> {
        self.blaetter
            .iter_mut()
            .flat_map(|b| b.leitungen.iter_mut())
            .find(|l| l.id == id)
            .ok_or(Fehler::LeitungUnbekannt(id))
    }

    /// Bestell-Angaben setzen (`None` = entfernen).
    /// Funktionstext setzen (leer = keiner, dann Vorschlag aus dem Plan).
    pub fn funktion_setzen(&mut self, id: Id, text: &str) -> Result<(), Fehler> {
        let text = text.trim();
        self.bauteil_mut(id)?.funktion = (!text.is_empty()).then(|| text.to_string());
        Ok(())
    }

    pub fn artikel_setzen(&mut self, id: Id, artikel: Option<Artikel>) -> Result<(), Fehler> {
        self.bauteil_mut(id)?.artikel = artikel;
        Ok(())
    }

    /// Kennzeichen für die nächste Klemme: weiter in `leiste` (z. B. "-X1"),
    /// sonst in der letzten Leiste des Plans, sonst "-X1:1".
    pub fn naechste_klemme(&self, leiste: Option<&str>) -> String {
        let klemmen: Vec<(&str, u32)> = self
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| {
                self.symbole
                    .get(&t.symbol)
                    .is_some_and(|s| s.art == SymbolArt::Klemme)
            })
            .filter_map(|t| t.kennzeichen.rsplit_once(':'))
            .map(|(l, n)| (l, n.parse().unwrap_or(0)))
            .collect();
        let leiste = leiste
            .or(klemmen
                .iter()
                .map(|(l, _)| *l)
                .max_by_key(|l| crate::stueckliste::natuerlich(l)))
            .unwrap_or("-X1");
        let nummer = klemmen
            .iter()
            .filter(|(l, _)| *l == leiste)
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(0);
        format!("{leiste}:{}", nummer.saturating_add(1))
    }

    /// Nächstes freies Kennzeichen, z. B. "-K3", wenn -K1 und -K2 vergeben sind.
    /// Klemmen ("-X1:5") zählen zur Leiste "-X1".
    pub fn naechstes_kennzeichen(&self, kennbuchstabe: &str) -> String {
        let vergeben: std::collections::BTreeSet<&str> = self
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .map(|t| geraet_von(&t.kennzeichen))
            .collect();
        (1..)
            .map(|n| format!("-{kennbuchstabe}{n}"))
            .find(|k| !vergeben.contains(k.as_str()))
            .expect("es gibt immer eine freie Nummer")
    }
}

/// Letzten Punkt nach `neu` ziehen. War die letzte Strecke senkrecht oder
/// waagerecht, bleibt sie es: dazwischen kommt ein Knick.
pub(super) fn ende_ziehen(punkte: &[Punkt], neu: Punkt) -> Vec<Punkt> {
    let mut v = punkte.to_vec();
    let n = v.len();
    let alt = v[n - 1];
    let nachbar = v[n - 2];
    v[n - 1] = neu;
    let gerade = neu.x == nachbar.x || neu.y == nachbar.y;
    if !gerade {
        let knick = if nachbar.x == alt.x {
            // war senkrecht: erst senkrecht weiter, dann waagerecht
            Punkt::neu(nachbar.x, neu.y)
        } else {
            Punkt::neu(neu.x, nachbar.y)
        };
        v.insert(n - 1, knick);
    }
    v
}

/// Doppelte Punkte und Punkte mitten auf einer Geraden entfernen.
pub(super) fn vereinfachen(punkte: &[Punkt]) -> Vec<Punkt> {
    let mut v: Vec<Punkt> = punkte.to_vec();
    loop {
        v.dedup();
        // ersten Punkt mitten auf einer Geraden suchen (auch Hin-und-zurück)
        let gerade = (1..v.len().saturating_sub(1)).find(|&i| {
            let (a, b, c) = (v[i - 1], v[i], v[i + 1]);
            (a.x == b.x && b.x == c.x) || (a.y == b.y && b.y == c.y)
        });
        match gerade {
            Some(i) => {
                v.remove(i);
            }
            None => return v,
        }
    }
}
