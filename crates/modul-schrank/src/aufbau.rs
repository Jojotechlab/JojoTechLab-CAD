//! Schrank-Aufbau: Geräte aus dem Plan auf Montageplatten setzen, prüfen, Liste.
//!
//! Maße sind **typische Werte** (Annahme, z. B. LS 1-polig = 1 TE = 18 mm breit).
//! Es gilt immer das Datenblatt des Herstellers. Pro Gerät änderbar.
//!
//! Was in den Schrank gehört, entscheidet die Tabelle [`MASSE`]: Taster, Leuchten,
//! Motoren usw. sitzen in der Tür oder im Feld und fehlen deshalb hier.

use std::collections::{BTreeMap, BTreeSet};

use ecad_core::aufbau::{RechteckMm, ueberlappen};
use ecad_core::{Einbau, Hutschiene, Kanal, Laenge, Montageplatte, Projekt, Punkt, SymbolArt};

/// Typische Maße (Breite, Höhe) in mm je Symbol. Nur diese Geräte kommen in den Schrank.
pub const MASSE: [(&str, f64, f64); 18] = [
    ("ls_1polig", 18.0, 90.0),
    ("ls_2polig", 36.0, 90.0),
    ("ls_3polig", 54.0, 90.0),
    ("ls_4polig", 72.0, 90.0),
    ("fi_2polig", 36.0, 90.0),
    ("fi_4polig", 72.0, 90.0),
    ("sicherung", 18.0, 90.0),
    ("hauptschalter", 54.0, 90.0),
    ("motorschutz", 45.0, 100.0),
    ("hauptkontakte", 45.0, 80.0),
    ("spule", 45.0, 80.0),
    ("ueberlastrelais", 45.0, 80.0),
    ("ueberlast_oeffner", 45.0, 80.0),
    ("zeitrelais", 18.0, 90.0),
    ("netzteil", 54.0, 90.0),
    ("trafo", 85.0, 80.0),
    // Kleines Gerät bis etwa 0,75 kW
    ("frequenzumrichter", 75.0, 145.0),
    ("klemme", 5.2, 45.0),
];

/// Schienen höchstens so weit füllen (Rest = Reserve, üblich etwa 20 %).
pub const RESERVE_GRENZE: f64 = 0.8;

/// Ein Gerät, das in den Schrank gehört.
#[derive(Debug, Clone, PartialEq)]
pub struct SchrankGeraet {
    /// Kennzeichen, bei Klemmen mit Nummer ("-X1:3")
    pub kennzeichen: String,
    pub breite: f64,
    pub hoehe: f64,
}

/// Sortierschlüssel: Einspeisung zuerst (Q, F), dann T/G, K, Rest, Klemmen (X) zuletzt.
fn reihenfolge(k: &str) -> (u8, String, u64, String) {
    let ohne = k.trim_start_matches(['=', '+', '-']);
    let buchstaben: String = ohne.chars().take_while(|c| c.is_alphabetic()).collect();
    let rest = &ohne[buchstaben.len()..];
    let ziffern: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let gruppe = match buchstaben.chars().next() {
        Some('Q') => 0,
        Some('F') => 1,
        Some('T' | 'G') => 2,
        Some('K') => 3,
        Some('X') => 9,
        _ => 5,
    };
    let nach = rest[ziffern.len()..].to_string();
    // Klemmen "-X1:3": Nummer nach dem Doppelpunkt natürlich sortieren
    let nach = match nach.strip_prefix(':') {
        Some(n) => format!("{:>8}", n),
        None => nach,
    };
    (gruppe, buchstaben, ziffern.parse().unwrap_or(0), nach)
}

/// Alle Geräte des Plans, die in den Schrank gehören, in Einbau-Reihenfolge.
/// Bei Geräten aus mehreren Teilen (Spule + Hauptkontakte) gilt das größte Maß.
pub fn geraete(projekt: &Projekt) -> Vec<SchrankGeraet> {
    let mut liste: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for teil in projekt.blaetter.iter().flat_map(|b| &b.bauteile) {
        let Some((_, b, h)) = MASSE.iter().find(|(n, _, _)| *n == teil.symbol) else {
            continue;
        };
        let klemme = projekt.symbole.get(&teil.symbol).map(|s| s.art) == Some(SymbolArt::Klemme);
        // Klemmen einzeln, sonst ein Eintrag pro Gerät (ohne Anschluss)
        let k = if klemme {
            teil.kennzeichen.clone()
        } else {
            teil.kennzeichen.split(':').next().unwrap_or("").to_string()
        };
        let e = liste.entry(k).or_insert((0.0, 0.0));
        e.0 = e.0.max(*b);
        e.1 = e.1.max(*h);
    }
    let mut v: Vec<SchrankGeraet> = liste
        .into_iter()
        .map(|(kennzeichen, (breite, hoehe))| SchrankGeraet {
            kennzeichen,
            breite,
            hoehe,
        })
        .collect();
    v.sort_by_cached_key(|g| reihenfolge(&g.kennzeichen));
    v
}

/// Platte mit Standard-Aufteilung: Kanal oben, dann abwechselnd Hutschiene
/// und Kanal (je 150 mm Geräte-Zone, Kanäle 60 mm), Kanäle links und rechts.
pub fn standard_platte(name: &str, breite_mm: i64, hoehe_mm: i64) -> Montageplatte {
    let mut p = Montageplatte::leer(name, breite_mm, hoehe_mm);
    let (b, h) = (breite_mm, hoehe_mm);
    let kanal = |x1, y1, x2, y2| Kanal {
        a: Punkt::mm(x1, y1),
        b: Punkt::mm(x2, y2),
    };
    p.kanaele.push(kanal(20, 20, b - 20, 80));
    let mut y = 80;
    while y + 210 <= h - 20 {
        p.schienen.push(Hutschiene {
            y: Laenge::mm(y + 75),
            von: Laenge::mm(90),
            bis: Laenge::mm(b - 90),
        });
        p.kanaele.push(kanal(20, y + 150, b - 20, y + 210));
        y += 210;
    }
    if y > 80 {
        p.kanaele.push(kanal(20, 80, 80, y - 60));
        p.kanaele.push(kanal(b - 80, 80, b - 20, y - 60));
    }
    p
}

/// Ist das Gerät schon auf irgendeiner Platte?
fn eingebaut(projekt: &Projekt) -> BTreeSet<String> {
    projekt
        .platten
        .iter()
        .flat_map(|p| &p.geraete)
        .map(|e| e.kennzeichen.clone())
        .collect()
}

/// Fehlende Geräte der Reihe nach auf die Schienen der Platte setzen
/// (links beginnend, bis 80 % der Schiene). Klemmen kommen auf die unterste Schiene,
/// die noch Platz hat. Gibt (gesetzt, kein Platz) zurück.
pub fn automatisch_platzieren(projekt: &mut Projekt, platte: usize) -> (usize, usize) {
    let schon = eingebaut(projekt);
    let fehlend: Vec<SchrankGeraet> = geraete(projekt)
        .into_iter()
        .filter(|g| !schon.contains(&g.kennzeichen))
        .collect();
    let Some(p) = projekt.platten.get_mut(platte) else {
        return (0, fehlend.len());
    };
    // Wie weit ist jede Schiene schon belegt (rechter Rand in mm)?
    let mut rand: Vec<f64> = p
        .schienen
        .iter()
        .enumerate()
        .map(|(i, s)| {
            p.geraete
                .iter()
                .filter(|e| p.schiene_von(e) == Some(i))
                .map(|e| e.rechteck_mm().2)
                .fold(s.von.als_mm() + 5.0, f64::max)
        })
        .collect();
    // Gruppe des letzten Geräts je Schiene: Klemmenleiste ("-X1") oder "" (Gerät).
    // Neue Gruppe = 10 mm Abstand (Platz für Endhalter und Beschriftung).
    let mut letzte: Vec<Option<String>> = vec![None; p.schienen.len()];
    let (mut gesetzt, mut ohne_platz) = (0, 0);
    for g in fehlend {
        let gruppe = match g.kennzeichen.split_once(':') {
            Some((leiste, _)) => leiste.to_string(),
            None => String::new(),
        };
        let klemme = !gruppe.is_empty();
        let mut reihe: Vec<usize> = (0..p.schienen.len()).collect();
        if klemme {
            reihe.reverse();
        }
        let abstand = |i: usize| match &letzte[i] {
            Some(l) if *l != gruppe => 10.0,
            _ => 0.0,
        };
        // Nur bis 80 % füllen: 20 % Reserve für spätere Erweiterungen
        let ende = |i: usize| {
            let s = &p.schienen[i];
            s.von.als_mm() + s.laenge_mm() * RESERVE_GRENZE
        };
        let frei = reihe
            .into_iter()
            .find(|&i| rand[i] + abstand(i) + g.breite <= ende(i) + 1e-6);
        match frei {
            Some(i) => {
                let x = rand[i] + abstand(i);
                let y = p.schienen[i].y.als_mm() - g.hoehe / 2.0;
                p.geraete.push(Einbau {
                    kennzeichen: g.kennzeichen,
                    position: Punkt::mm_f(x, y),
                    breite: Laenge::mm_f(g.breite),
                    hoehe: Laenge::mm_f(g.hoehe),
                });
                rand[i] = x + g.breite;
                letzte[i] = Some(gruppe);
                gesetzt += 1;
            }
            None => ohne_platz += 1,
        }
    }
    (gesetzt, ohne_platz)
}

/// Gerät verschieben (linke obere Ecke). Raster 1 mm; liegt die Mitte
/// nahe einer Schiene (±20 mm), rastet das Gerät mittig auf ihr ein.
pub fn verschieben(projekt: &mut Projekt, platte: usize, kennzeichen: &str, x_mm: f64, y_mm: f64) {
    let Some(p) = projekt.platten.get_mut(platte) else {
        return;
    };
    let schienen: Vec<f64> = p.schienen.iter().map(|s| s.y.als_mm()).collect();
    let Some(e) = p.geraete.iter_mut().find(|e| e.kennzeichen == kennzeichen) else {
        return;
    };
    let h = e.hoehe.als_mm();
    let mut y = y_mm.round();
    if let Some(s) = schienen.iter().find(|s| (y + h / 2.0 - **s).abs() <= 20.0) {
        y = s - h / 2.0;
    }
    e.position = Punkt::mm_f(x_mm.round(), y);
}

/// Gerät von der Platte nehmen. `true`, wenn es dort war.
pub fn entfernen(projekt: &mut Projekt, platte: usize, kennzeichen: &str) -> bool {
    let Some(p) = projekt.platten.get_mut(platte) else {
        return false;
    };
    let vorher = p.geraete.len();
    p.geraete.retain(|e| e.kennzeichen != kennzeichen);
    p.geraete.len() != vorher
}

/// Belegung je Schiene: (belegt mm, Länge mm).
pub fn belegung(p: &Montageplatte) -> Vec<(f64, f64)> {
    (0..p.schienen.len())
        .map(|i| {
            let belegt = p
                .geraete
                .iter()
                .filter(|e| p.schiene_von(e) == Some(i))
                .map(|e| e.breite.als_mm())
                .sum::<f64>()
                + 0.0; // leere Summe wäre -0
            (belegt, p.schienen[i].laenge_mm())
        })
        .collect()
}

/// Prüfen: (Warnung?, Text). Überlappung, außerhalb, auf Kanal, nicht im Plan,
/// doppelt, nicht eingebaut (Hinweis), Schiene fast voll (Hinweis).
pub fn pruefen(projekt: &Projekt) -> Vec<(bool, String)> {
    let mut befunde = Vec::new();
    if projekt.platten.is_empty() {
        return befunde;
    }
    let im_plan: BTreeSet<String> = geraete(projekt)
        .into_iter()
        .map(|g| g.kennzeichen)
        .collect();
    let mut gesehen = BTreeSet::new();
    for p in &projekt.platten {
        let platte: RechteckMm = (0.0, 0.0, p.breite.als_mm(), p.hoehe.als_mm());
        for (i, e) in p.geraete.iter().enumerate() {
            let r = e.rechteck_mm();
            let k = &e.kennzeichen;
            if !gesehen.insert(k.clone()) {
                befunde.push((true, format!("{k} ist mehrfach eingebaut")));
            }
            if !im_plan.contains(k) {
                befunde.push((
                    true,
                    format!("{k} ({}) steht nicht im Stromlaufplan", p.name),
                ));
            }
            if r.0 < platte.0 || r.1 < platte.1 || r.2 > platte.2 || r.3 > platte.3 {
                befunde.push((true, format!("{k} ragt über die Platte {}", p.name)));
            }
            if p.kanaele.iter().any(|c| ueberlappen(r, c.rechteck_mm())) {
                befunde.push((true, format!("{k} liegt auf einem Kabelkanal")));
            }
            for andere in &p.geraete[i + 1..] {
                if ueberlappen(r, andere.rechteck_mm()) {
                    befunde.push((true, format!("{k} überlappt {}", andere.kennzeichen)));
                }
            }
            if p.schiene_von(e).is_none() {
                befunde.push((false, format!("{k} sitzt auf keiner Hutschiene")));
            }
        }
        for (i, (belegt, laenge)) in belegung(p).into_iter().enumerate() {
            if laenge > 0.0 && belegt / laenge > RESERVE_GRENZE + 1e-6 {
                befunde.push((
                    false,
                    format!(
                        "{}: Schiene {} zu {:.0} % belegt (wenig Reserve)",
                        p.name,
                        i + 1,
                        belegt / laenge * 100.0
                    ),
                ));
            }
        }
    }
    let fehlt: Vec<String> = im_plan.difference(&gesehen).cloned().collect();
    if !fehlt.is_empty() {
        befunde.push((false, format!("Noch nicht eingebaut: {}", fehlt.join(", "))));
    }
    befunde
}

/// Einbauliste als CSV (Trennzeichen ;).
pub fn als_csv(projekt: &Projekt) -> String {
    let mut zeilen = Vec::new();
    for p in &projekt.platten {
        for e in &p.geraete {
            let schiene = p
                .schiene_von(e)
                .map(|i| (i + 1).to_string())
                .unwrap_or_default();
            let geraet = e.kennzeichen.split(':').next().unwrap_or("");
            let artikel = projekt
                .blaetter
                .iter()
                .flat_map(|b| &b.bauteile)
                .filter(|t| t.kennzeichen.split(':').next() == Some(geraet))
                .find_map(|t| t.artikel.as_ref())
                .map(|a| a.bezeichnung.clone())
                .unwrap_or_default();
            let (x, y) = (e.position.x.als_mm(), e.position.y.als_mm());
            zeilen.push(vec![
                p.name.clone(),
                e.kennzeichen.clone(),
                schiene,
                zahl(x),
                zahl(y),
                zahl(e.breite.als_mm()),
                zahl(e.hoehe.als_mm()),
                artikel,
            ]);
        }
    }
    ecad_core::stueckliste::csv(
        &[
            "Platte",
            "Kennzeichen",
            "Schiene",
            "x mm",
            "y mm",
            "Breite mm",
            "Höhe mm",
            "Artikel",
        ],
        &zeilen,
    )
}

/// Zahl mit Komma (deutsch), ohne unnötige Nachkommastellen.
fn zahl(v: f64) -> String {
    let t = format!("{:.1}", v);
    t.trim_end_matches(".0").replace('.', ",")
}

#[cfg(test)]
mod tests;
