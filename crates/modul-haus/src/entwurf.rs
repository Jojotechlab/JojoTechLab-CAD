//! Entwurf für den Stromlaufplan: Was im Grundriss steht und im Stromlaufplan noch
//! fehlt, kommt auf ein neues Blatt. Je Stromkreis ein Block:
//!
//! ```text
//!  L1 ──────────────────────────────
//!      -UV1-F1          -UV1-F2       LS-Schalter
//!      -S3                            Schalter
//!      -E2     -X3      -X4           Verbraucher
//!  N  ──────────────────────────────
//!  PE ──────────────────────────────
//! ```
//!
//! Leitungen zeichnet der Mensch: Welcher Schalter welche Leuchte schaltet, steht
//! nicht im Grundriss.

use ecad_core::{Bauteil, Fehler, Id, Laenge, Lage, Projekt, Punkt, SchienenSatz, WERT};

use crate::stromlaufplan::mehrpolig;
use crate::verknuepfung::{Stand, einsetzen, uebersicht};
use crate::verteiler::{Teilart, teilart};

/// Breite einer Spalte: Platz für Symbol, Kennzeichen und Querverweis.
const SPALTE: i64 = 30;
/// Abstand der ersten Spalte vom linken Rand.
const RAND: i64 = 15;

/// Alle fehlenden Geräte einsetzen. Gibt die neuen Blätter zurück (leer = es fehlt
/// nichts). Bei einem Fehler bleibt der Plan, wie er war.
pub fn fehlende_einsetzen(projekt: &mut Projekt) -> Result<Vec<Id>, Fehler> {
    let mut bloecke: Vec<Block> = projekt
        .stromkreise
        .iter()
        .map(|k| k.name.as_str())
        .chain([""]) // am Ende: Geräte ohne Stromkreis
        .map(Block::neu)
        .collect();
    let mut vorbild = None;
    for g in uebersicht(projekt) {
        let platz = g.grundriss.first();
        let teil = platz.and_then(|p| projekt.bauteil_nach_id(p.teil));
        let (Stand::FehltImStromlaufplan, Some(teil)) = (g.stand, teil) else {
            continue;
        };
        vorbild = vorbild.or(platz.map(|p| p.blatt));
        let eigener = bloecke.iter().position(|b| b.kreis == g.stromkreis);
        let letzter = bloecke.len() - 1;
        let block = &mut bloecke[eigener.unwrap_or(letzter)];
        if teilart(&teil.symbol) == Some(Teilart::Schalter) {
            block.schalter.push(teil.id);
        } else {
            block.verbraucher.push(teil.id);
        }
        block.drehstrom |= drehstrom(&teil.symbol);
    }
    let Some(vorbild) = vorbild else {
        return Ok(Vec::new());
    };
    bloecke.retain(|b| b.spalten() > 0);
    let mut bau = Bau {
        projekt: projekt.clone(),
        vorbild,
        blaetter: Vec::new(),
        x: 0,
        rechts: 0,
    };
    for b in &bloecke {
        bau.block(b)?;
    }
    *projekt = bau.projekt;
    Ok(bau.blaetter)
}

/// Neues Blatt für den Stromlaufplan (mit Schienen) oder für den Grundriss (1:50).
/// Papier und Formblatt wie auf dem Blatt `vorbild`.
pub fn blatt_anlegen(
    projekt: &mut Projekt,
    stromlaufplan: bool,
    vorbild: Id,
) -> Result<Id, Fehler> {
    let stamm = if stromlaufplan {
        "Stromlaufplan Haus"
    } else {
        "Grundriss"
    };
    let belegt = |n: &String| projekt.blaetter.iter().any(|b| b.name == *n);
    let mut namen = std::iter::once(stamm.to_string()).chain((2..).map(|n| format!("{stamm} {n}")));
    let name = namen.find(|n| !belegt(n)).unwrap_or_default();
    // Herd oder Durchlauferhitzer im Haus: L1, L2 und L3
    let mut teile = projekt.blaetter.iter().flat_map(|b| &b.bauteile);
    let satz = if teile.any(|t| drehstrom(&t.symbol)) {
        SchienenSatz::Drehstrom
    } else {
        SchienenSatz::Wechselstrom
    };
    let papier = projekt.blatt(vorbild);
    let papier = papier.map(|b| (b.vorlage, b.formblatt.clone()));
    let id = projekt.blatt_anlegen(name);
    if let Some(b) = projekt.blaetter.last_mut() {
        (b.vorlage, b.formblatt) = papier.unwrap_or_default();
        b.massstab = (!stromlaufplan).then_some(50);
    }
    if stromlaufplan {
        projekt.schienen_satz_standard(id, satz)?;
    }
    Ok(id)
}

/// Hängt das Gerät an drei Außenleitern? Gilt für die Symbole beider Pläne.
fn drehstrom(symbol: &str) -> bool {
    let symbol = mehrpolig(symbol).unwrap_or(symbol);
    matches!(symbol, "herd_5polig" | "durchlauferhitzer_4polig")
}

/// Die fehlenden Geräte eines Stromkreises.
struct Block {
    /// "" = kein Stromkreis
    kreis: String,
    schalter: Vec<Id>,
    verbraucher: Vec<Id>,
    drehstrom: bool,
}

impl Block {
    fn neu(kreis: &str) -> Block {
        Block {
            kreis: kreis.into(),
            schalter: Vec::new(),
            verbraucher: Vec::new(),
            drehstrom: false,
        }
    }

    fn spalten(&self) -> usize {
        self.schalter.len().max(self.verbraucher.len())
    }
}

struct Bau {
    projekt: Projekt,
    /// Neue Blätter bekommen das Papier von diesem
    vorbild: Id,
    blaetter: Vec<Id>,
    /// Nächste freie Spalte und letzte mögliche, in mm
    x: i64,
    rechts: i64,
}

impl Bau {
    fn neues_blatt(&mut self) -> Result<(), Fehler> {
        let id = blatt_anlegen(&mut self.projekt, true, self.vorbild)?;
        let bereich = self.projekt.format_von(id).zeichenbereich();
        self.x = bereich.min.x.als_mm() as i64 + RAND;
        self.rechts = bereich.max.x.als_mm() as i64 - RAND;
        self.blaetter.push(id);
        Ok(())
    }

    fn block(&mut self, b: &Block) -> Result<(), Fehler> {
        // Der dreipolige LS-Schalter braucht links mehr Platz
        let vorne = if b.drehstrom { 10 } else { 0 };
        let breite = vorne + SPALTE * b.spalten() as i64;
        if self.blaetter.is_empty() || self.x + breite - SPALTE > self.rechts {
            self.neues_blatt()?;
        }
        self.x += vorne;
        for i in 0..b.spalten() {
            // Sehr viele Geräte in einem Kreis: auf dem nächsten Blatt weiter
            if self.x > self.rechts {
                self.neues_blatt()?;
            }
            let blatt = self.blaetter[self.blaetter.len() - 1];
            let [schutz, schalter, verbraucher] = self.zeilen(blatt);
            let x = Laenge::mm(self.x);
            let ort = |y| Lage::bei(Punkt::neu(x, y).auf_raster(Laenge::mm_f(2.5)));
            if i == 0 && !b.kreis.is_empty() {
                self.schutz(b, blatt, ort(schutz))?;
            }
            if let Some(id) = b.schalter.get(i) {
                einsetzen(&mut self.projekt, *id, blatt, ort(schalter))?;
            }
            if let Some(id) = b.verbraucher.get(i) {
                einsetzen(&mut self.projekt, *id, blatt, ort(verbraucher))?;
            }
            self.x += SPALTE;
        }
        Ok(())
    }

    /// Höhen für LS-Schalter, Schalter, Verbraucher: zwischen den Schienen verteilt.
    fn zeilen(&self, blatt: Id) -> [Laenge; 3] {
        let schienen = self.projekt.blatt(blatt).map(|b| b.schienen.as_slice());
        let (mut oben, mut unten) = (Laenge(0), Laenge(i64::MAX));
        for s in schienen.unwrap_or_default() {
            if s.potenzial.starts_with('L') {
                oben = oben.max(s.y);
            } else {
                unten = unten.min(s.y);
            }
        }
        let erste = oben + Laenge::mm(20);
        let letzte = unten - Laenge::mm(20);
        [erste, Laenge((erste.0 + letzte.0) / 2), letzte]
    }

    /// LS-Schalter des Stromkreises, wenn es noch keinen Schutz dafür gibt. Ein FI
    /// zählt nicht: Er schützt nicht vor Überlast und Kurzschluss.
    fn schutz(&mut self, b: &Block, blatt: Id, lage: Lage) -> Result<(), Fehler> {
        let p = &mut self.projekt;
        let mut name = schutz_name(p, &b.kreis);
        let gleich = |t: &&Bauteil| t.kennzeichen == name;
        let ist_schutz = |t: &Bauteil| {
            let s = p.symbole.get(&t.symbol);
            let vom_kreis = t.stromkreis.as_deref() == Some(b.kreis.as_str());
            s.is_some_and(|s| s.kennbuchstabe == "F")
                && !t.symbol.starts_with("fi_")
                && (vom_kreis || (gleich(&t) && t.symbol.starts_with("ls_")))
        };
        let teile = || p.blaetter.iter().flat_map(|b| &b.bauteile);
        if teile().any(ist_schutz) {
            return Ok(());
        }
        // Heißt schon etwas anderes so, z. B. der Motorschutz im Schaltschrank?
        if teile().any(|t| gleich(&t)) {
            name = p.naechstes_kennzeichen("F");
        }
        let symbol = if b.drehstrom {
            "ls_3polig"
        } else {
            "ls_1polig"
        };
        crate::verknuepfung::symbol_holen(p, symbol);
        let id = p.bauteil_setzen(blatt, symbol, name, lage)?;
        p.stromkreis_zuordnen(id, Some(&b.kreis))?;
        let kreis = p.stromkreis(&b.kreis).cloned().unwrap_or_default();
        p.daten_setzen(id, WERT, &kreis.schutz)?; // z. B. "B16"
        p.funktion_setzen(id, &kreis.bezeichnung)
    }
}

/// Kennzeichen des LS-Schalters: im Verteiler, z. B. "-UV1-F1" für Stromkreis F1.
/// Ohne (eindeutigen) Verteiler nur "-F1".
fn schutz_name(projekt: &Projekt, kreis: &str) -> String {
    // Andere Namen ("Küche") sind kein Kennzeichen: nächste freie Nummer
    let nummer = kreis.strip_prefix('F').unwrap_or_default();
    if nummer.is_empty() || !nummer.chars().all(|c| c.is_ascii_digit()) {
        return projekt.naechstes_kennzeichen("F");
    }
    let teile = projekt.blaetter.iter().flat_map(|b| &b.bauteile);
    let verteiler: Vec<&str> = teile
        .filter(|t| t.symbol == "verteiler")
        .map(|t| t.kennzeichen.as_str())
        .collect();
    match verteiler[..] {
        [einer] => format!("{einer}-{kreis}"),
        _ => format!("-{kreis}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verknuepfung;
    use ecad_core::Stromkreis;

    fn teile(p: &Projekt, blatt: Id) -> Vec<(String, String)> {
        let b = p.blatt(blatt).unwrap();
        let teile = b.bauteile.iter();
        teile
            .map(|t| (t.kennzeichen.clone(), t.symbol.clone()))
            .collect()
    }

    #[test]
    fn beispiel_wird_zum_entwurf() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        let blaetter = fehlende_einsetzen(&mut p).unwrap();
        assert_eq!(blaetter.len(), 1);
        let namen = [
            ("-UV1-F1", "ls_1polig"),
            ("-S3", "ausschalter_kontakt"),
            ("-E2", "leuchte_3polig"),
            ("-X3", "steckdose_3polig"),
            ("-UV1-F2", "ls_1polig"),
            ("-X4", "steckdose_3polig"),
            ("-UV1-F3", "ls_3polig"),
            ("-E3", "herd_5polig"),
        ];
        assert_eq!(
            teile(&p, blaetter[0]),
            namen.map(|(k, s)| (k.to_string(), s.to_string()))
        );
        assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
        // Stromkreise sind dabei, der Herd braucht Drehstrom
        let blatt = p.blatt(blaetter[0]).unwrap();
        assert_eq!(blatt.schienen.len(), 5);
        let kreis = |k: &str| {
            let t = blatt.bauteile.iter().find(|t| t.kennzeichen == k).unwrap();
            t.stromkreis.clone()
        };
        assert_eq!(kreis("-X4").as_deref(), Some("F2"));
        assert_eq!(kreis("-UV1-F3").as_deref(), Some("F3"));
        // Alles liegt im Rahmen, nichts übereinander
        let bereich = p.format_von(blaetter[0]).zeichenbereich();
        for t in &blatt.bauteile {
            assert!(bereich.enthaelt(t.lage.position), "{}", t.kennzeichen);
            let gleich = |x: &&ecad_core::Bauteil| x.lage.position == t.lage.position;
            assert_eq!(blatt.bauteile.iter().filter(gleich).count(), 1);
        }
        // Beim zweiten Mal fehlt nichts mehr
        let vorher = p.clone();
        assert!(fehlende_einsetzen(&mut p).unwrap().is_empty());
        assert_eq!(p, vorher);
    }

    #[test]
    fn viele_geraete_brauchen_mehr_blaetter() {
        let mut p = Projekt::neu("Haus");
        crate::symbole_hinzufuegen(&mut p);
        let b = p.blatt_anlegen("Grundriss");
        let a3 = ecad_core::Blattformat::a3_quer();
        p.vorlage_setzen(b, a3, false).unwrap();
        p.stromkreis_anlegen(Stromkreis::neu("Küche", "")).unwrap();
        for i in 0..40 {
            let lage = Lage::bei(Punkt::mm(20 + 10 * i, 50));
            let name = format!("-X{}", i + 1);
            let id = p.bauteil_setzen(b, "steckdose", name, lage).unwrap();
            p.stromkreis_zuordnen(id, Some("Küche")).unwrap();
        }
        let blaetter = fehlende_einsetzen(&mut p).unwrap();
        assert!(blaetter.len() >= 3, "{}", blaetter.len());
        let namen: Vec<&str> = p.blaetter.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            namen[..3],
            ["Grundriss", "Stromlaufplan Haus", "Stromlaufplan Haus 2"]
        );
        for id in &blaetter {
            assert_eq!(p.format_von(*id), a3, "gleiches Papier wie der Grundriss");
            let bereich = p.format_von(*id).zeichenbereich();
            for t in &p.blatt(*id).unwrap().bauteile {
                assert!(bereich.enthaelt(t.lage.position), "{}", t.kennzeichen);
            }
        }
        // Kein Kennzeichen aus "Küche": der LS-Schalter heißt -F1, und es gibt nur einen
        let f: Vec<String> = blaetter
            .iter()
            .flat_map(|b| teile(&p, *b))
            .filter(|(_, s)| s == "ls_1polig")
            .map(|(k, _)| k)
            .collect();
        assert_eq!(f, ["-F1"]);
    }

    #[test]
    fn fi_ersetzt_den_ls_schalter_nicht() {
        let mut p = Projekt::neu("Haus");
        crate::symbole_hinzufuegen(&mut p);
        verknuepfung::symbol_holen(&mut p, "fi_2polig");
        let b = p.blatt_anlegen("Grundriss");
        p.stromkreis_anlegen(Stromkreis::neu("F1", "Bad")).unwrap();
        // FI und Steckdose gehören zum Stromkreis: Der LS-Schalter fehlt noch
        for (symbol, name, x) in [("fi_2polig", "-F1", 150), ("steckdose", "-X1", 50)] {
            let lage = Lage::bei(Punkt::mm(x, 50));
            let id = p.bauteil_setzen(b, symbol, name, lage).unwrap();
            p.stromkreis_zuordnen(id, Some("F1")).unwrap();
        }
        let neu = fehlende_einsetzen(&mut p).unwrap();
        let da = teile(&p, neu[0]);
        assert_eq!(da[0], ("-F2".to_string(), "ls_1polig".to_string()));
        assert_eq!(da[1].1, "steckdose_3polig");
    }

    #[test]
    fn ein_schutz_je_stromkreis() {
        let mut p = Projekt::neu("Haus");
        crate::symbole_hinzufuegen(&mut p);
        verknuepfung::symbol_holen(&mut p, "ls_1polig");
        verknuepfung::symbol_holen(&mut p, "sicherung");
        let b = p.blatt_anlegen("Grundriss");
        let lage = |x| Lage::bei(Punkt::mm(x, 50));
        // -F1 gibt es schon, gehört aber zu etwas anderem
        p.bauteil_setzen(b, "sicherung", "-F1", lage(200)).unwrap();
        for (i, kreis) in ["F1", "Küche"].into_iter().enumerate() {
            p.stromkreis_anlegen(Stromkreis::neu(kreis, "")).unwrap();
            let (name, x) = (format!("-X{}", i + 1), 20 + 20 * i as i64);
            let id = p.bauteil_setzen(b, "steckdose", name, lage(x)).unwrap();
            p.stromkreis_zuordnen(id, Some(kreis)).unwrap();
        }
        let schutz = |p: &Projekt| -> Vec<(String, Option<String>)> {
            let teile = p.blaetter.iter().flat_map(|b| &b.bauteile);
            teile
                .filter(|t| t.symbol == "ls_1polig")
                .map(|t| (t.kennzeichen.clone(), t.stromkreis.clone()))
                .collect()
        };
        fehlende_einsetzen(&mut p).unwrap();
        let soll = [("-F2", "F1"), ("-F3", "Küche")];
        let soll = soll.map(|(k, s)| (k.to_string(), Some(s.to_string())));
        assert_eq!(schutz(&p), soll);
        // Später kommt eine Steckdose dazu: Der Schutz ist schon da
        for (i, kreis) in ["F1", "Küche"].into_iter().enumerate() {
            let (name, x) = (format!("-X{}", i + 3), 60 + 20 * i as i64);
            let id = p.bauteil_setzen(b, "steckdose", name, lage(x)).unwrap();
            p.stromkreis_zuordnen(id, Some(kreis)).unwrap();
        }
        assert_eq!(fehlende_einsetzen(&mut p).unwrap().len(), 1);
        assert_eq!(schutz(&p), soll);
    }
}
