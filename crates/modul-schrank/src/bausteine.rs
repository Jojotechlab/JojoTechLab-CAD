//! Fertige Bausteine: Selbsthaltung, Direktanlauf, Wendeschaltung, Stern-Dreieck.
//!
//! ⚠ Sicherheitsrelevant: Es sind Lehrbuch-Beispiele zum Anpassen. Auslegung,
//! Schutz, Not-Halt und Verriegelung prüft immer eine Elektrofachkraft.
//!
//! Jede Schaltung bringt kurze Potenzialschienen mit (24V+, L1 …). Der Name
//! verbindet sie mit den Schienen im restlichen Plan.

use ecad_core::{Fehler, Id, Laenge, Lage, Projekt, Punkt, Teilplan};

pub struct Baustein {
    pub name: &'static str,
    pub info: &'static str,
    pub teil: Teilplan,
}

/// Zeichenhilfe: ein leeres Blatt, Maße in mm.
struct Zeichner {
    p: Projekt,
    b: Id,
}

type Ergebnis = Result<(), Fehler>;

impl Zeichner {
    fn neu() -> Zeichner {
        let mut p = Projekt::neu("Baustein");
        crate::symbole_hinzufuegen(&mut p);
        let b = p.blatt_anlegen("1");
        Zeichner { p, b }
    }

    fn setzen(&mut self, symbol: &str, bmk: &str, x: i64, y: i64) -> Result<Id, Fehler> {
        let lage = Lage::bei(Punkt::mm(x, y));
        self.p.bauteil_setzen(self.b, symbol, bmk, lage)
    }

    /// Kontakt mit eigenen Nummern, z. B. 13/14 → 23/24.
    fn kontakt(
        &mut self,
        symbol: &str,
        bmk: &str,
        (x, y): (i64, i64),
        [oben, unten]: [&str; 2],
    ) -> Ergebnis {
        // Erst unter fremdem Namen: 13/14 kann am Gerät schon vergeben sein
        let id = self.setzen(symbol, &format!("{bmk}_neu"), x, y)?;
        let pins: Vec<String> = {
            let s = &self.p.symbole[symbol];
            s.pins.iter().map(|p| p.nummer.clone()).collect()
        };
        let teile = self.p.blaetter.iter_mut().flat_map(|b| &mut b.bauteile);
        for t in teile.filter(|t| t.id == id) {
            t.kennzeichen = bmk.into();
            for (pin, nummer) in pins.iter().zip([oben, unten]) {
                if pin != nummer {
                    t.anschluesse.insert(pin.clone(), nummer.into());
                }
            }
        }
        Ok(())
    }

    fn leitung(&mut self, punkte: &[(i64, i64)]) -> Ergebnis {
        let p: Vec<Punkt> = punkte.iter().map(|(x, y)| Punkt::mm(*x, *y)).collect();
        self.p.leitung_ziehen(self.b, &p).map(|_| ())
    }

    fn funktion(&mut self, id: Id, text: &str) -> Ergebnis {
        self.p.funktion_setzen(id, text)
    }

    /// Schiene mit Namen links am Anfang.
    fn schiene(&mut self, potenzial: &str, y: i64, von: i64, bis: i64) -> Ergebnis {
        let id = self.p.schiene_setzen(self.b, potenzial, Laenge::mm(y))?;
        let s = self.p.blaetter[0].schienen.iter_mut().find(|s| s.id == id);
        if let Some(s) = s {
            (s.von, s.bis) = (Laenge::mm(von), Laenge::mm(bis));
        }
        Ok(())
    }

    fn text(&mut self, x: i64, y: i64, text: &str) -> Ergebnis {
        let h = Laenge::mm_f(2.5);
        self.p.text_setzen(self.b, Punkt::mm(x, y), text, h)?;
        Ok(())
    }
}

const WARNUNG: &str = "Beispiel! Prüfung durch Elektrofachkraft.";

/// Aus- und Ein-Taster mit Selbsthaltung. Kontaktkette bei x, endet bei (x, `y_ende`).
/// `halten` = Geräte, deren Schließer den Ein-Taster überbrückt.
fn aus_ein(z: &mut Zeichner, x: i64, ein: &str, halten: (&str, [&str; 2])) -> Ergebnis {
    let e = z.setzen("taster", ein, x, 60)?;
    z.funktion(e, "Ein")?;
    z.kontakt("schliesser", halten.0, (x + 20, 60), halten.1)?;
    z.leitung(&[(x, 50), (x, 55)])?;
    z.leitung(&[(x, 50), (x + 20, 50), (x + 20, 55)])?;
    z.leitung(&[(x, 65), (x, 70)])?;
    z.leitung(&[(x + 20, 65), (x + 20, 70), (x, 70)])
}

fn aus_taster(z: &mut Zeichner, x: i64) -> Ergebnis {
    let a = z.setzen("taster_oeffner", "-S1", x, 30)?;
    z.funktion(a, "Aus")
}

fn selbsthaltung(z: &mut Zeichner) -> Ergebnis {
    z.schiene("24V+", 15, 0, 60)?;
    z.schiene("24V-", 105, 0, 60)?;
    aus_taster(z, 20)?;
    z.leitung(&[(20, 15), (20, 25)])?;
    z.leitung(&[(20, 35), (20, 50)])?;
    aus_ein(z, 20, "-S2", ("-Q1", ["13", "14"]))?;
    z.setzen("spule", "-Q1", 20, 90)?;
    z.leitung(&[(20, 70), (20, 85)])?;
    z.leitung(&[(20, 95), (20, 105)])?;
    z.text(0, 5, WARNUNG)
}

/// Drehstrom-Schienen über dem Hauptstromteil.
fn drehstrom(z: &mut Zeichner, bis: i64) -> Ergebnis {
    for (i, l) in ["L1", "L2", "L3"].iter().enumerate() {
        z.schiene(l, 10 * i as i64, 0, bis)?;
    }
    Ok(())
}

/// Drei senkrechte Leitungen bei x-10, x, x+10.
fn dreifach(z: &mut Zeichner, x: i64, von: i64, bis: i64) -> Ergebnis {
    for d in [-10, 0, 10] {
        z.leitung(&[(x + d, von), (x + d, bis)])?;
    }
    Ok(())
}

/// Steuerung für einen Motor: Motorschutz-Kontakt, Aus, Ein, Schütz -Q2.
fn direktanlauf(z: &mut Zeichner) -> Ergebnis {
    drehstrom(z, 60)?;
    z.setzen("motorschutz", "-Q1", 30, 40)?;
    for (d, y) in [(-10, 0), (0, 10), (10, 20)] {
        z.leitung(&[(30 + d, y), (30 + d, 35)])?;
    }
    z.setzen("hauptkontakte", "-Q2", 30, 70)?;
    dreifach(z, 30, 45, 65)?;
    z.setzen("motor", "-M1", 30, 100)?;
    dreifach(z, 30, 75, 90)?;
    z.schiene("PE", 120, 0, 60)?;
    z.leitung(&[(30, 110), (30, 120)])?;
    // Steuerung rechts daneben
    z.schiene("24V+", 0, 80, 140)?;
    z.schiene("24V-", 120, 80, 140)?;
    z.kontakt("schliesser", "-Q1", (100, 15), ["13", "14"])?;
    z.leitung(&[(100, 0), (100, 10)])?;
    aus_taster(z, 100)?;
    z.leitung(&[(100, 20), (100, 25)])?;
    z.leitung(&[(100, 35), (100, 50)])?;
    aus_ein(z, 100, "-S2", ("-Q2", ["13", "14"]))?;
    z.setzen("spule", "-Q2", 100, 100)?;
    z.leitung(&[(100, 70), (100, 95)])?;
    z.leitung(&[(100, 105), (100, 120)])?;
    z.text(0, -10, WARNUNG)
}

fn wendeschaltung(z: &mut Zeichner) -> Ergebnis {
    drehstrom(z, 110)?;
    z.setzen("motorschutz", "-Q1", 30, 40)?;
    for (d, y) in [(-10, 0), (0, 10), (10, 20)] {
        z.leitung(&[(30 + d, y), (30 + d, 35)])?;
    }
    z.setzen("hauptkontakte", "-Q2", 30, 80)?;
    z.setzen("hauptkontakte", "-Q3", 80, 80)?;
    dreifach(z, 30, 45, 75)?;
    // Abzweig zu -Q3, oben gleiche Reihenfolge
    for (i, d) in [-10, 0, 10].into_iter().enumerate() {
        let y = 50 + 5 * i as i64;
        z.leitung(&[(30 + d, y), (80 + d, y), (80 + d, 75)])?;
    }
    // Unten: L1 und L3 getauscht
    dreifach(z, 30, 85, 115)?;
    for (d, y, ziel) in [(-10, 90, 40), (0, 95, 30), (10, 100, 20)] {
        z.leitung(&[(80 + d, 85), (80 + d, y), (ziel, y)])?;
    }
    z.setzen("motor", "-M1", 30, 125)?;
    z.schiene("PE", 145, 0, 110)?;
    z.leitung(&[(30, 135), (30, 145)])?;
    // Steuerung
    z.schiene("24V+", 0, 125, 235)?;
    z.schiene("24V-", 145, 125, 235)?;
    z.kontakt("schliesser", "-Q1", (140, 15), ["13", "14"])?;
    z.leitung(&[(140, 0), (140, 10)])?;
    aus_taster(z, 140)?;
    z.leitung(&[(140, 20), (140, 25)])?;
    z.leitung(&[(140, 35), (140, 50)])?;
    z.leitung(&[(140, 40), (190, 40), (190, 50)])?;
    for (x, ein, q, andere) in [(140, "-S2", "-Q2", "-Q3"), (190, "-S3", "-Q3", "-Q2")] {
        aus_ein(z, x, ein, (q, ["13", "14"]))?;
        z.kontakt("oeffner", andere, (x, 95), ["21", "22"])?;
        z.setzen("spule", q, x, 125)?;
        z.leitung(&[(x, 70), (x, 90)])?;
        z.leitung(&[(x, 100), (x, 120)])?;
        z.leitung(&[(x, 130), (x, 145)])?;
    }
    z.text(145, 82, "Verriegelung")?;
    z.text(0, -10, WARNUNG)
}

/// -Q2 Netz, -Q3 Stern, -Q4 Dreieck, -K1 Zeitrelais (15/16 öffnet, 17/18 schließt).
fn stern_dreieck(z: &mut Zeichner) -> Ergebnis {
    drehstrom(z, 120)?;
    z.setzen("motorschutz", "-Q1", 20, 35)?;
    for (d, y) in [(-10, 0), (0, 10), (10, 20)] {
        z.leitung(&[(20 + d, y), (20 + d, 30)])?;
    }
    z.setzen("hauptkontakte", "-Q2", 20, 70)?;
    z.setzen("hauptkontakte", "-Q4", 65, 70)?;
    z.setzen("hauptkontakte", "-Q3", 105, 105)?;
    dreifach(z, 20, 40, 65)?;
    z.setzen("motor_6", "-M1", 20, 105)?;
    dreifach(z, 20, 75, 95)?;
    // Dreieck: U1–W2, V1–U2, W1–V2
    for (i, d) in [-10, 0, 10].into_iter().enumerate() {
        let (oben, unten) = (45 + 5 * i as i64, 135 - 5 * i as i64);
        z.leitung(&[(20 + d, oben), (65 + d, oben), (65 + d, 65)])?;
        z.leitung(&[
            (65 + d, 75),
            (65 + d, unten),
            (20 + d, unten),
            (20 + d, 115),
        ])?;
        // Abzweig zum Sternschütz
        let y = 90 - 5 * i as i64;
        z.leitung(&[(65 + d, y), (105 + d, y), (105 + d, 100)])?;
    }
    // Sternpunkt
    z.leitung(&[(95, 110), (95, 115), (115, 115), (115, 110)])?;
    z.leitung(&[(105, 110), (105, 115)])?;
    z.schiene("PE", 145, 0, 120)?;
    z.leitung(&[(35, 105), (40, 105), (40, 145)])?;
    // Steuerung
    z.schiene("24V+", 0, 130, 240)?;
    z.schiene("24V-", 145, 130, 240)?;
    z.kontakt("schliesser", "-Q1", (140, 15), ["13", "14"])?;
    z.leitung(&[(140, 0), (140, 10)])?;
    aus_taster(z, 140)?;
    z.leitung(&[(140, 20), (140, 25)])?;
    z.leitung(&[(140, 35), (140, 50)])?;
    aus_ein(z, 140, "-S2", ("-Q2", ["13", "14"]))?;
    let q2 = z.setzen("spule", "-Q2", 140, 125)?;
    z.funktion(q2, "Netzschütz")?;
    z.leitung(&[(140, 70), (140, 120)])?;
    z.leitung(&[(140, 130), (140, 145)])?;
    let k1 = z.setzen("zeitrelais", "-K1", 170, 125)?;
    z.funktion(k1, "Umschaltzeit")?;
    z.leitung(&[(140, 75), (170, 75), (170, 120)])?;
    z.leitung(&[(170, 130), (170, 145)])?;
    let zweige = [
        (195, "oeffner", ["15", "16"], "-Q4", "-Q3", "Sternschütz"),
        (
            220,
            "schliesser",
            ["17", "18"],
            "-Q3",
            "-Q4",
            "Dreieckschütz",
        ),
    ];
    let mut links = 170;
    for (x, zeitkontakt, nummern, sperre, q, name) in zweige {
        z.leitung(&[(links, 75), (x, 75), (x, 80)])?;
        links = x;
        z.kontakt(zeitkontakt, "-K1", (x, 85), nummern)?;
        z.kontakt("oeffner", sperre, (x, 105), ["21", "22"])?;
        let s = z.setzen("spule", q, x, 125)?;
        z.funktion(s, name)?;
        z.leitung(&[(x, 90), (x, 100)])?;
        z.leitung(&[(x, 110), (x, 120)])?;
        z.leitung(&[(x, 130), (x, 145)])?;
    }
    z.text(180, 70, "-K1 schaltet verzögert")?;
    z.text(0, -10, WARNUNG)
}

/// Alle eingebauten Bausteine.
pub fn bausteine() -> Vec<Baustein> {
    type Zeichnen = fn(&mut Zeichner) -> Ergebnis;
    let liste: [(&str, &str, Zeichnen); 4] = [
        (
            "Selbsthaltung",
            "Aus- und Ein-Taster, Schütz hält sich selbst (24 V)",
            selbsthaltung,
        ),
        (
            "Direktanlauf",
            "Motorschutz, Schütz, Motor und Steuerung mit Selbsthaltung",
            direktanlauf,
        ),
        (
            "Wendeschaltung",
            "Motor rechts und links herum, Schütze gegenseitig verriegelt",
            wendeschaltung,
        ),
        (
            "Stern-Dreieck",
            "Anlauf in Stern, Zeitrelais schaltet auf Dreieck um",
            stern_dreieck,
        ),
    ];
    let bauen = |(name, info, zeichnen): (&'static str, &'static str, Zeichnen)| {
        let mut z = Zeichner::neu();
        // Tests zeichnen jeden Baustein: ein Fehler fällt dort auf
        zeichnen(&mut z).ok()?;
        let b = &z.p.blaetter[0];
        let ids = b.bauteile.iter().map(|t| t.id);
        let ids = ids.chain(b.leitungen.iter().map(|l| l.id));
        let ids = ids.chain(b.schienen.iter().map(|s| s.id));
        let ids = ids.chain(b.texte.iter().map(|t| t.id)).collect();
        Some(Baustein {
            name,
            info,
            teil: z.p.teilplan(z.b, &ids, Laenge::mm_f(2.5)),
        })
    };
    liste.into_iter().filter_map(bauen).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_bausteine_sind_sauber_und_passen_auf_a4() {
        let alle = bausteine();
        assert_eq!(alle.len(), 4);
        for b in alle {
            let mut p = Projekt::neu("T");
            let blatt = p.blatt_anlegen("1");
            // Auch zweimal: das zweite Mal mit neuen Kennzeichen
            for _ in 0..2 {
                p.teilplan_einfuegen(blatt, &b.teil, Punkt::mm(25, 15))
                    .unwrap_or_else(|e| panic!("{}: {e}", b.name));
            }
            let liste = ecad_core::netzliste(&p, blatt).unwrap();
            assert!(
                liste.offene_pins.is_empty(),
                "{}: {:?}",
                b.name,
                liste.offene_pins
            );
            assert!(liste.kurzschluesse().is_empty(), "{}", b.name);
            let platz = ecad_core::Blattformat::a4_quer().zeichenbereich();
            for l in &p.blaetter[0].leitungen {
                assert!(
                    l.punkte.iter().all(|q| platz.enthaelt(*q)),
                    "{}: {:?}",
                    b.name,
                    l.punkte
                );
            }
        }
    }
}
