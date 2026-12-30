//! Haus-Symbole für den Stromlaufplan: die Geräte aus dem Grundriss mit allen
//! Anschlüssen (Stil angelehnt an DIN EN 60617, eigene Zeichnung).
//!
//! Strom fließt von oben (L1) nach unten (N, PE). Schalter sind in Ruhe
//! gezeichnet, der kleine Zacken am Betätiger heißt: Der Schalter rastet ein.
//!
//! ```text
//!  Steckdose    Leuchte     Ausschalter   Wechselschalter   Kreuzschalter
//!     | L         | L           | L            | L            1 |   | 2
//!   ┌─┴─┐        (X)──┐    ├─v─ /         ├─v─ /                |   |
//!   └┬─┬┘         |   |         |            1 |   | 2        3 |   | 4
//!   N| |PE       N|   |PE       | 1
//! ```
//!
//! Anschlussnamen sind bei jedem Hersteller anders. "L" ist der gemeinsame
//! Anschluss, "1" und "2" sind die geschalteten. Am Bauteil lassen sie sich ändern.

use ecad_core::{Fehler, Form, Id, PinDef, Projekt, Punkt, SymbolArt, SymbolDef};

use crate::bastel::pin_f;
use crate::symbole::{bogen, pin, symbol};

mod melder;

/// Werkzeug-Leiste "Stromlaufplan" im Reiter Haus: (Symbolname, Anzeigename).
/// Schutzgeräte, Taster, Trafo und Klemme kommen aus der Grundbibliothek.
pub const STROMLAUFPLAN: [(&str, &str); 20] = [
    ("steckdose_3polig", "Steckdose (L, N, PE)"),
    ("leuchte_3polig", "Leuchte (L, N, PE)"),
    ("ausschalter_kontakt", "Ausschalter"),
    ("serienschalter_kontakt", "Serienschalter"),
    ("wechselschalter_kontakt", "Wechselschalter"),
    ("kreuzschalter_kontakt", "Kreuzschalter"),
    ("taster", "Taster"),
    ("bewegungsmelder_kontakt", "Bewegungsmelder (L, N, 1)"),
    ("klingel_2polig", "Klingel"),
    ("trafo", "Klingeltrafo"),
    ("herd_5polig", "Herd (L1–L3, N, PE)"),
    ("durchlauferhitzer_4polig", "Durchlauferhitzer (L1–L3, PE)"),
    ("stecker_3polig", "Stecker (L, N, PE)"),
    ("fi_2polig", "FI (RCD) 2-polig"),
    ("fi_4polig", "FI (RCD) 4-polig"),
    ("ls_1polig", "LS-Schalter 1-polig"),
    ("ls_2polig", "LS-Schalter 2-polig"),
    ("ls_3polig", "LS-Schalter 3-polig"),
    ("ls_4polig", "LS-Schalter 4-polig"),
    ("klemme", "Klemme (Abzweigdose)"),
];

/// Welches Symbol im Stromlaufplan zu einem Symbol im Grundriss gehört.
/// Eine Abzweigdose sind dort einzelne Klemmen. `None` = keines: der Verteiler und
/// der Rauchmelder (Batterie).
pub fn mehrpolig(grundriss: &str) -> Option<&'static str> {
    Some(match grundriss {
        "steckdose" | "steckdose_2fach" => "steckdose_3polig",
        "leuchte" => "leuchte_3polig",
        "ausschalter" => "ausschalter_kontakt",
        "serienschalter" => "serienschalter_kontakt",
        "wechselschalter" => "wechselschalter_kontakt",
        "kreuzschalter" => "kreuzschalter_kontakt",
        "taster_haus" => "taster",
        "herd" => "herd_5polig",
        "durchlauferhitzer" => "durchlauferhitzer_4polig",
        "bewegungsmelder" => "bewegungsmelder_kontakt",
        "klingel" => "klingel_2polig",
        "abzweigdose" => "klemme",
        _ => return None,
    })
}

/// Umgekehrt: welches Symbol im Grundriss zu einem Symbol im Stromlaufplan passt.
pub fn einpolig(stromlaufplan: &str) -> Option<&'static str> {
    Some(match stromlaufplan {
        "steckdose_3polig" => "steckdose",
        "leuchte_3polig" | "lampe" => "leuchte",
        "ausschalter_kontakt" => "ausschalter",
        "serienschalter_kontakt" => "serienschalter",
        "wechselschalter_kontakt" => "wechselschalter",
        "kreuzschalter_kontakt" => "kreuzschalter",
        "taster" => "taster_haus",
        "herd_5polig" => "herd",
        "durchlauferhitzer_4polig" => "durchlauferhitzer",
        "bewegungsmelder_kontakt" => "bewegungsmelder",
        "klingel_2polig" => "klingel",
        "klemme" => "abzweigdose",
        _ => return None,
    })
}

/// Gehört das Symbol sicher zum Stromlaufplan eines Hauses? Lampe, Taster und Klemme
/// gibt es auch im Schaltschrank, die zählen nicht.
pub fn nur_haus(stromlaufplan: &str) -> bool {
    let beides = ["lampe", "taster", "klemme"];
    einpolig(stromlaufplan).is_some() && !beides.contains(&stromlaufplan)
}

/// Senkrechter Strich vom Anschluss (y = ±5) bis `y`.
fn strich(x: f64, y: f64) -> Form {
    Form::linie_mm(&[(x, 5.0 * y.signum()), (x, y)])
}

/// Rastende Betätigung von Hand: Strich mit Zacken nach links, am Ende ein
/// Querstrich. `rechts` = zur anderen Seite.
fn betaetiger(ab: f64, rechts: bool) -> Vec<Form> {
    let r = if rechts { 1.0 } else { -1.0 };
    let ende = ab + 4.0 * r;
    vec![
        Form::linie_mm(&[
            (ab, 0.0),
            (ab + 1.5 * r, 0.0),
            (ab + 2.0 * r, 0.9),
            (ab + 2.5 * r, 0.0),
            (ende, 0.0),
        ]),
        Form::linie_mm(&[(ende, -1.25), (ende, 1.25)]),
    ]
}

/// Schließer-Zunge: Drehpunkt unten bei x, oben offen.
fn zunge(x: f64) -> Form {
    Form::linie_mm(&[(x, 5.0), (x, 2.5), (x - 2.25, -2.0)])
}

/// Kasten mit Zuleitungen, für Verbraucher mit mehreren Anschlüssen.
fn kasten(halbe_breite: f64, oben: &[f64], unten: &[f64]) -> Vec<Form> {
    let mut g = vec![Form::rechteck_mm(
        (-halbe_breite, -2.0),
        (halbe_breite, 2.0),
    )];
    g.extend(oben.iter().map(|x| strich(*x, -2.0)));
    g.extend(unten.iter().map(|x| strich(*x, 2.0)));
    g
}

/// Gestrichelte Linie als kurze Stücke.
fn gestrichelt(a: (f64, f64), b: (f64, f64)) -> Vec<Form> {
    let stuecke = 5;
    let punkt = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    (0..stuecke)
        .map(|i| {
            let t = |n: f64| (i as f64 + n) / (stuecke as f64 - 0.4);
            Form::linie_mm(&[punkt(t(0.0)), punkt(t(0.6))])
        })
        .collect()
}

/// Die eigenen Symbole dieser Leiste (ohne die aus der Grundbibliothek).
pub fn stromlaufplan_symbole() -> Vec<SymbolDef> {
    let d = 2.5 * std::f64::consts::FRAC_1_SQRT_2;
    let mut ausschalter = symbol(
        "ausschalter_kontakt",
        "S",
        vec![pin("L", 0, -5), pin("1", 0, 5)],
        {
            let mut g = vec![strich(0.0, -2.5), zunge(0.0)];
            g.extend(betaetiger(-1.25, false));
            g
        },
    );
    ausschalter.art = SymbolArt::Schliesser;
    let mut alle = vec![
        symbol(
            "steckdose_3polig",
            "X",
            vec![pin("L", 0, -5), pin_2_5("N", false), pin_2_5("PE", true)],
            {
                let mut g = kasten(5.0, &[0.0], &[-2.5, 2.5]);
                // Kleines Steckdosen-Zeichen wie im Grundriss
                g.push(bogen((0.0, 0.9), 1.9, 180.0, 360.0));
                g.push(Form::linie_mm(&[(-1.9, 0.9), (1.9, 0.9)]));
                g.push(Form::linie_mm(&[(-1.4, -1.0), (1.4, -1.0)]));
                g
            },
        ),
        symbol(
            "leuchte_3polig",
            "E",
            vec![pin("L", 0, -5), pin("N", 0, 5), pin("PE", 5, 5)],
            vec![
                strich(0.0, -2.5),
                Form::kreis_mm((0.0, 0.0), 2.5),
                Form::linie_mm(&[(-d, -d), (d, d)]),
                Form::linie_mm(&[(-d, d), (d, -d)]),
                strich(0.0, 2.5),
                // Schutzleiter am Gehäuse
                Form::linie_mm(&[(2.5, 0.0), (5.0, 0.0), (5.0, 5.0)]),
            ],
        ),
        ausschalter,
        // Zwei Schließer mit gemeinsamer Zuleitung, jeder mit eigener Wippe
        symbol(
            "serienschalter_kontakt",
            "S",
            vec![
                pin_f("L", 0.0, -7.5),
                pin_2_5("1", false),
                pin_2_5("2", true),
            ],
            {
                let mut g = vec![
                    Form::linie_mm(&[(0.0, -7.5), (0.0, -3.75)]),
                    Form::linie_mm(&[(-2.5, -2.5), (-2.5, -3.75), (2.5, -3.75), (2.5, -2.5)]),
                    zunge(-2.5),
                    zunge(2.5),
                ];
                g.extend(betaetiger(-3.6, false));
                g.extend(betaetiger(1.25, true));
                g
            },
        ),
        // Umschalter: liegt in Ruhe an "1"
        symbol(
            "wechselschalter_kontakt",
            "S",
            vec![pin("L", 0, -5), pin_2_5("1", false), pin_2_5("2", true)],
            {
                let mut g = vec![
                    Form::linie_mm(&[(0.0, -5.0), (0.0, -2.5), (-2.1, 2.7)]),
                    Form::linie_mm(&[(-2.5, 5.0), (-2.5, 2.25), (-1.0, 2.25)]),
                    strich(2.5, 2.25),
                ];
                g.extend(betaetiger(-1.0, false));
                g
            },
        ),
        // Zwei Umschalter mit gekreuzten Leitungen: durchgezogen = Ruhe,
        // gestrichelt = betätigt
        symbol(
            "kreuzschalter_kontakt",
            "S",
            vec![
                pin_f("1", -2.5, -5.0),
                pin_f("2", 2.5, -5.0),
                pin_2_5("3", false),
                pin_2_5("4", true),
            ],
            {
                let mut g = Vec::new();
                for x in [-2.5, 2.5] {
                    g.push(strich(x, -2.5));
                    g.push(strich(x, 2.5));
                    g.push(Form::linie_mm(&[(x, -2.0), (x, 2.0)]));
                }
                g.extend(gestrichelt((-2.1, -2.1), (2.1, 2.1)));
                g.extend(gestrichelt((2.1, -2.1), (-2.1, 2.1)));
                for (x, y) in [(-2.5, -2.5), (2.5, -2.5), (-2.5, 2.5), (2.5, 2.5)] {
                    g.push(Form::kreis_mm((x, y), 0.5));
                }
                g.extend(betaetiger(-2.5, false));
                g
            },
        ),
        symbol(
            "herd_5polig",
            "E",
            vec![
                pin("L1", -5, -5),
                pin("L2", 0, -5),
                pin("L3", 5, -5),
                pin_2_5("N", false),
                pin_2_5("PE", true),
            ],
            {
                let mut g = kasten(7.5, &[-5.0, 0.0, 5.0], &[-2.5, 2.5]);
                g.push(Form::kreis_mm((-2.0, 0.0), 1.25));
                g.push(Form::kreis_mm((2.0, 0.0), 1.25));
                g
            },
        ),
        symbol(
            "durchlauferhitzer_4polig",
            "E",
            vec![
                pin("L1", -5, -5),
                pin("L2", 0, -5),
                pin("L3", 5, -5),
                pin("PE", 0, 5),
            ],
            {
                let mut g = kasten(7.5, &[-5.0, 0.0, 5.0], &[0.0]);
                g.push(Form::text_mm((0.0, 0.0), "DLE", 2.5));
                g
            },
        ),
    ];
    alle.extend(melder::symbole());
    alle
}

/// Anschluss unten links oder rechts, 2,5 mm neben der Mitte.
fn pin_2_5(nummer: &str, rechts: bool) -> PinDef {
    pin_f(nummer, if rechts { 2.5 } else { -2.5 }, 5.0)
}

/// Beispielblatt: Stromlaufplan zum Grundriss aus `crate::beispiel_blatt`, fertig
/// verdrahtet. Gleiche Kennzeichen = gleiche Geräte.
///
/// Nur ein Beispiel zum Ausprobieren, keine geprüfte Schaltung!
pub fn beispiel_blatt(projekt: &mut Projekt) -> Result<Id, Fehler> {
    let neue = crate::entwurf::fehlende_einsetzen(projekt)?;
    let b = *neue.first().ok_or(Fehler::BlattUnbekannt(Id(0)))?;
    projekt.blatt_umbenennen(b, "Stromlaufplan Wohnzimmer")?;
    let blatt = projekt.blatt(b).cloned();
    let blatt = blatt.ok_or(Fehler::BlattUnbekannt(b))?;
    let pin = |p: &Projekt, name: &str, pin: &str| -> Result<Punkt, Fehler> {
        let mut teile = blatt.bauteile.iter();
        let teil = teile.find(|t| t.kennzeichen == name);
        let ort = teil.and_then(|t| p.pin_position(t, pin));
        ort.ok_or_else(|| Fehler::SymbolUnbekannt(format!("{name}:{pin}")))
    };
    // Senkrecht zu einer Potenzialschiene
    for (name, anschluss, potenzial) in [
        ("-UV1-F1", "1", "L1"),
        ("-UV1-F2", "1", "L2"),
        ("-UV1-F3", "1", "L1"),
        ("-UV1-F3", "3", "L2"),
        ("-UV1-F3", "5", "L3"),
        ("-E2", "N", "N"),
        ("-E2", "PE", "PE"),
        ("-X3", "N", "N"),
        ("-X3", "PE", "PE"),
        ("-X4", "N", "N"),
        ("-X4", "PE", "PE"),
        ("-E3", "N", "N"),
        ("-E3", "PE", "PE"),
    ] {
        let von = pin(projekt, name, anschluss)?;
        if let Some(s) = blatt.schienen.iter().find(|s| s.potenzial == potenzial) {
            projekt.leitung_ziehen(b, &[von, Punkt::neu(von.x, s.y)])?;
        }
    }
    // Von Anschluss zu Anschluss, mit einem waagerechten Stück dazwischen.
    // `true` = Abzweig: beginnt an der Leitung, die schon da ist
    for ((teil, anschluss), (ziel, ziel_pin), abzweig) in [
        (("-UV1-F1", "2"), ("-S3", "L"), false),
        (("-S3", "1"), ("-E2", "L"), false),
        (("-UV1-F1", "2"), ("-X3", "L"), true),
        (("-UV1-F2", "2"), ("-X4", "L"), false),
        (("-UV1-F3", "2"), ("-E3", "L1"), false),
        (("-UV1-F3", "4"), ("-E3", "L2"), false),
        (("-UV1-F3", "6"), ("-E3", "L3"), false),
    ] {
        let (von, nach) = (
            pin(projekt, teil, anschluss)?,
            pin(projekt, ziel, ziel_pin)?,
        );
        let y = von.y + ecad_core::Laenge::mm(5);
        let mut punkte = vec![von, Punkt::neu(von.x, y), Punkt::neu(nach.x, y), nach];
        if abzweig {
            punkte.remove(0);
        }
        if von.x == nach.x {
            punkte = vec![von, nach];
        }
        projekt.leitung_ziehen(b, &punkte)?;
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbole::{PALETTE, installationssymbole};

    #[test]
    fn beispiel_ist_richtig_verdrahtet() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        let b = beispiel_blatt(&mut p).unwrap();
        assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
        let netze = ecad_core::netzliste(&p, b).unwrap();
        assert!(netze.offene_pins.is_empty(), "{}", netze.als_text());
        let netz = |name: &str, pin: &str| netze.netz_von(name, pin).unwrap().name.clone();
        for (name, pin, potenzial) in [
            ("-UV1-F1", "1", "L1"),
            ("-UV1-F2", "1", "L2"),
            ("-UV1-F3", "5", "L3"),
            ("-E2", "N", "N"),
            ("-E2", "PE", "PE"),
            ("-X3", "N", "N"),
            ("-X4", "PE", "PE"),
            ("-E3", "PE", "PE"),
        ] {
            assert_eq!(netz(name, pin), potenzial, "{name}:{pin}");
        }
        // Hinter F1: Steckdose direkt, Leuchte erst hinter dem Schalter
        assert_eq!(netz("-X3", "L"), netz("-UV1-F1", "2"));
        assert_eq!(netz("-S3", "L"), netz("-UV1-F1", "2"));
        assert_eq!(netz("-E2", "L"), netz("-S3", "1"));
        assert_ne!(netz("-E2", "L"), netz("-S3", "L"));
        assert_ne!(netz("-X4", "L"), netz("-X3", "L"));
    }

    #[test]
    fn leiste_enthaelt_alle_eigenen_symbole() {
        let grund = ecad_lib::grundsymbole();
        for s in stromlaufplan_symbole() {
            assert!(
                STROMLAUFPLAN.iter().any(|(n, _)| *n == s.name),
                "{}",
                s.name
            );
            assert!(!grund.iter().any(|g| g.name == s.name), "{}", s.name);
            assert!(!s.einpolig, "{}", s.name);
        }
        for (name, _) in STROMLAUFPLAN {
            let eigene = stromlaufplan_symbole();
            let da = eigene.iter().chain(&grund).any(|s| s.name == name);
            assert!(da, "{name} fehlt");
        }
    }

    #[test]
    fn anschluesse_liegen_im_raster_und_an_einer_linie() {
        let raster = ecad_core::Laenge::mm_f(2.5);
        for s in stromlaufplan_symbole() {
            for p in &s.pins {
                let ort = format!("{}:{}", s.name, p.nummer);
                assert_eq!(p.position.auf_raster(raster), p.position, "{ort}");
                let beruehrt = s.grafik.iter().any(|f| match f {
                    Form::Linie { punkte } => {
                        punkte.first() == Some(&p.position) || punkte.last() == Some(&p.position)
                    }
                    _ => false,
                });
                assert!(beruehrt, "{ort} hat keine Anschlusslinie");
            }
        }
    }

    #[test]
    fn jedes_grundriss_symbol_hat_ein_gegenstueck() {
        let anzahl = |liste: &[SymbolDef], name: &str| {
            let s = liste.iter().find(|s| s.name == name);
            s.map(|s| s.pins.len()).unwrap_or_default()
        };
        let mut alle = stromlaufplan_symbole();
        alle.extend(ecad_lib::grundsymbole());
        for (name, _) in PALETTE {
            let Some(partner) = mehrpolig(name) else {
                assert!(["verteiler", "rauchmelder"].contains(&name), "{name}");
                continue;
            };
            assert!(anzahl(&alle, partner) >= 2, "{name}: {partner}");
            // Und wieder zurück (2-fach-Steckdose wird zur einfachen)
            let zurueck = einpolig(partner).unwrap();
            assert_eq!(
                anzahl(&installationssymbole(), zurueck),
                if zurueck == "abzweigdose" { 4 } else { 1 }
            );
            assert!(name.starts_with(zurueck), "{name}: {zurueck}");
        }
    }

    #[test]
    fn nur_haus_sind_genau_die_eigenen_symbole() {
        // Der Stecker hat im Grundriss kein Gegenstück
        let mut eigene: Vec<String> = stromlaufplan_symbole()
            .into_iter()
            .map(|s| s.name)
            .filter(|n| n != "stecker_3polig")
            .collect();
        eigene.sort();
        let mut liste: Vec<&str> = STROMLAUFPLAN.iter().map(|(n, _)| *n).collect();
        liste.retain(|n| nur_haus(n));
        liste.sort();
        assert_eq!(liste, eigene);
    }
}
