//! Startpunkte für neue Symbole: Vorlagen und "Symbol aus Markierung".

use std::collections::BTreeMap;

use ecad_core::geometrie::auf_strecke;
use ecad_core::{Form, Punkt, Quelle, SymbolArt, SymbolDef, Teilplan};

use crate::symbol_editor::{SYMBOL_RASTER, leer, pin_setzen};

/// Vorlagen: (Name, was es ist).
pub const VORLAGEN: [(&str, &str); 5] = [
    ("schliesser", "Kontakt, Schließer"),
    ("oeffner", "Kontakt, Öffner"),
    ("spule", "Spule"),
    ("kasten_2", "Kasten, 2 Anschlüsse"),
    ("kasten_8", "Kasten, 8 Anschlüsse"),
];

/// Symbol aus einer Vorlage. Danach frei änderbar.
pub fn vorlage(name: &str) -> Option<SymbolDef> {
    let linie = |p: &[(f64, f64)]| Form::linie_mm(p);
    let (bmk, art, grafik, pins): (_, _, Vec<Form>, Vec<(f64, f64, &str)>) = match name {
        "schliesser" => (
            "S",
            SymbolArt::Schliesser,
            vec![
                linie(&[(0.0, -5.0), (0.0, -2.5)]),
                linie(&[(-2.0, -2.0), (0.0, 2.5), (0.0, 5.0)]),
            ],
            vec![(0.0, -5.0, "13"), (0.0, 5.0, "14")],
        ),
        "oeffner" => (
            "S",
            SymbolArt::Oeffner,
            vec![
                linie(&[(0.0, -5.0), (0.0, -2.0), (2.0, -2.0)]),
                linie(&[(1.5, -2.8), (0.0, 2.5), (0.0, 5.0)]),
            ],
            vec![(0.0, -5.0, "21"), (0.0, 5.0, "22")],
        ),
        "spule" => (
            "K",
            SymbolArt::Spule,
            vec![
                Form::rechteck_mm((-3.5, -2.0), (3.5, 2.0)),
                linie(&[(0.0, -5.0), (0.0, -2.0)]),
                linie(&[(0.0, 2.0), (0.0, 5.0)]),
            ],
            vec![(0.0, -5.0, "A1"), (0.0, 5.0, "A2")],
        ),
        "kasten_2" => (
            "A",
            SymbolArt::Allgemein,
            vec![
                Form::rechteck_mm((-5.0, -5.0), (5.0, 5.0)),
                linie(&[(0.0, -7.5), (0.0, -5.0)]),
                linie(&[(0.0, 5.0), (0.0, 7.5)]),
            ],
            vec![(0.0, -7.5, "1"), (0.0, 7.5, "2")],
        ),
        "kasten_8" => {
            let x = [-15.0, -5.0, 5.0, 15.0];
            let mut g = vec![Form::rechteck_mm((-20.0, -7.5), (20.0, 7.5))];
            let mut p = Vec::new();
            for (x, (oben, unten)) in
                x.into_iter()
                    .zip([("1", "5"), ("2", "6"), ("3", "7"), ("4", "8")])
            {
                g.push(linie(&[(x, -10.0), (x, -7.5)]));
                g.push(linie(&[(x, 7.5), (x, 10.0)]));
                p.push((x, -10.0, oben));
                p.push((x, 10.0, unten));
            }
            ("A", SymbolArt::Allgemein, g, p)
        }
        _ => return None,
    };
    let mut s = leer("mein_symbol", bmk);
    s.art = art;
    s.grafik = grafik;
    for (x, y, nr) in pins {
        pin_setzen(&mut s, Punkt::mm_f(x, y), SYMBOL_RASTER);
        if let Some(p) = s.pins.last_mut() {
            p.nummer = nr.into();
        }
    }
    s.pins.sort_by_key(|p| p.nummer.parse::<u32>().unwrap_or(0));
    Some(s)
}

fn wurzel(v: &mut [usize], mut i: usize) -> usize {
    while v[i] != i {
        v[i] = v[v[i]];
        i = v[i];
    }
    i
}

/// Aus einem Stück Plan ein einziges Symbol machen.
///
/// Alle offenen Anschlüsse und losen Leitungsenden werden Pins. Sind zwei davon
/// innen mit einer Leitung verbunden, merkt sich das Symbol das für die Netzliste.
/// Herkunft und Lizenz (z. B. KiCad) der benutzten Symbole bleiben erhalten.
pub fn aus_teilplan(t: &Teilplan, name: &str) -> SymbolDef {
    let mut s = leer(name, "X");
    let mut quellen: Vec<Quelle> = Vec::new();
    // Punkt → Nummer; `gruppe` = Union-Find über verbundene Punkte
    let mut nummer: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let mut orte: Vec<(Punkt, usize)> = Vec::new();
    let mut gruppe: Vec<usize> = Vec::new();
    let mut ort = |p: Punkt, orte: &mut Vec<(Punkt, usize)>, gruppe: &mut Vec<usize>| {
        let i = *nummer.entry((p.x.0, p.y.0)).or_insert_with(|| {
            orte.push((p, 0));
            gruppe.push(gruppe.len());
            orte.len() - 1
        });
        orte[i].1 += 1;
        i
    };
    for b in &t.bauteile {
        let Some(def) = t.symbole.get(&b.symbol) else {
            continue;
        };
        s.grafik
            .extend(def.grafik.iter().map(|f| f.platzieren(&b.lage)));
        if t.bauteile.len() == 1 {
            s.kennbuchstabe.clone_from(&def.kennbuchstabe);
            s.art = def.art;
        }
        if let Some(q) = def.quelle.as_ref().filter(|q| !quellen.contains(q)) {
            quellen.push(q.clone());
        }
        let mut pins: BTreeMap<&str, usize> = BTreeMap::new();
        for p in &def.pins {
            let i = ort(b.lage.anwenden(p.position), &mut orte, &mut gruppe);
            pins.insert(&p.nummer, i);
        }
        for g in &def.verbunden {
            let mut g = g.iter().filter_map(|n| pins.get(n.as_str()).copied());
            if let Some(a) = g.next() {
                for b in g {
                    let (a, b) = (wurzel(&mut gruppe, a), wurzel(&mut gruppe, b));
                    gruppe[a] = b;
                }
            }
        }
    }
    for l in &t.leitungen {
        s.grafik.push(Form::Linie {
            punkte: l.punkte.clone(),
        });
        let enden = l.enden().map(|p| ort(p, &mut orte, &mut gruppe));
        for b in enden {
            let (a, b) = (wurzel(&mut gruppe, enden[0]), wurzel(&mut gruppe, b));
            gruppe[a] = b;
        }
    }
    // Abzweige: ein Punkt liegt mitten auf einer Leitung
    for l in &t.leitungen {
        let [anfang, _] = l.enden();
        let a = orte.iter().position(|(p, _)| *p == anfang);
        for (i, (p, anzahl)) in orte.iter_mut().enumerate() {
            let p = *p;
            if !l.enden().contains(&p) && l.strecken().any(|(x, y)| auf_strecke(p, x, y)) {
                *anzahl += 1;
                if let Some(a) = a {
                    let (a, b) = (wurzel(&mut gruppe, a), wurzel(&mut gruppe, i));
                    gruppe[a] = b;
                }
            }
        }
    }
    for f in &t.texte {
        s.grafik
            .extend(f.zeilen(&f.text).into_iter().map(|(p, z)| Form::Text {
                position: p,
                text: z.to_string(),
                hoehe: f.hoehe,
            }));
    }
    let mut innen: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (i, (p, anzahl)) in orte.into_iter().enumerate() {
        if anzahl == 1
            && let Some(nr) = pin_setzen(&mut s, p, SYMBOL_RASTER)
        {
            innen.entry(wurzel(&mut gruppe, i)).or_default().push(nr);
        }
    }
    s.verbunden = innen.into_values().filter(|g| g.len() > 1).collect();
    s.quelle = quellen.into_iter().reduce(|a, b| Quelle {
        herkunft: format!("{}; {}", a.herkunft, b.herkunft),
        lizenz: if a.lizenz == b.lizenz {
            a.lizenz
        } else {
            format!("{}; {}", a.lizenz, b.lizenz)
        },
    });
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol_editor::pruefen;
    use ecad_core::{Lage, Projekt};

    #[test]
    fn vorlagen_sind_gueltig() {
        for (n, _) in VORLAGEN {
            let s = vorlage(n).unwrap();
            assert!(pruefen(&s).is_empty(), "{n}: {:?}", pruefen(&s));
        }
        assert!(vorlage("gibt es nicht").is_none());
    }

    #[test]
    fn markierung_wird_ein_symbol() {
        let mut p = Projekt::neu("T");
        let mut k = vorlage("schliesser").unwrap();
        k.name = "s".into();
        k.quelle = Some(Quelle {
            herkunft: "KiCad: Switch".into(),
            lizenz: "CC-BY-SA 4.0".into(),
        });
        p.symbol_hinzufuegen(k).unwrap();
        let b = p.blatt_anlegen("1");
        // Zwei Kontakte parallel, oben und unten je eine Leitung mit losem Ende
        p.bauteil_setzen(b, "s", "-S1", Lage::bei(Punkt::mm(50, 50)))
            .unwrap();
        p.bauteil_setzen(b, "s", "-S2", Lage::bei(Punkt::mm(60, 50)))
            .unwrap();
        for y in [45, 55] {
            p.leitung_ziehen(b, &[Punkt::mm(50, y), Punkt::mm(60, y)])
                .unwrap();
            p.leitung_ziehen(b, &[Punkt::mm(60, y), Punkt::mm(70, y)])
                .unwrap();
        }
        let ids = p.im_rechteck(b, Punkt::mm(0, 0), Punkt::mm(200, 200));
        let t = p.teilplan(b, &ids, SYMBOL_RASTER);
        let s = aus_teilplan(&t, "parallel");
        assert_eq!(s.pins.len(), 2, "{:?}", s.pins);
        assert!(s.verbunden.is_empty(), "oben und unten sind getrennt");
        assert_eq!(s.quelle.as_ref().unwrap().lizenz, "CC-BY-SA 4.0");
        assert!(pruefen(&s).is_empty());
        // Nur die beiden Leitungen oben: innen verbunden
        let ids = p.im_rechteck(b, Punkt::mm(49, 44), Punkt::mm(71, 46));
        let s = aus_teilplan(&p.teilplan(b, &ids, SYMBOL_RASTER), "draht");
        assert_eq!(s.verbunden, vec![vec!["1".to_string(), "2".to_string()]]);
    }
}
