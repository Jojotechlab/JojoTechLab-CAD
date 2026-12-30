//! Netzliste eines Blatts berechnen (Regeln siehe `netze`).

use super::{Anschluss, Netz, Netzliste};
use crate::geometrie::{Punkt, auf_strecke};
use crate::modell::{Blatt, Id, Projekt, SymbolArt};
use crate::schnell::{SchnellMap, SchnellSet};
use crate::strecken::StreckenIndex;

/// Einfache Union-Find-Struktur ("Wer gehört zu welcher Gruppe?").
/// Die Wurzel ist immer der kleinste Knoten der Gruppe.
struct Gruppen {
    eltern: Vec<usize>,
}

impl Gruppen {
    fn neu(anzahl: usize) -> Gruppen {
        Gruppen {
            eltern: (0..anzahl).collect(),
        }
    }

    fn wurzel(&mut self, mut i: usize) -> usize {
        while self.eltern[i] != i {
            self.eltern[i] = self.eltern[self.eltern[i]]; // Pfad verkürzen
            i = self.eltern[i];
        }
        i
    }

    fn verbinden(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.wurzel(a), self.wurzel(b));
        if ra != rb {
            self.eltern[ra.max(rb)] = ra.min(rb);
        }
    }
}

/// Anschluss ohne eigene Texte: (Kennzeichen, Pin).
type Pin<'a> = (&'a str, &'a str);

/// Sammelt pro Gruppe, was dazugehört. Texte werden erst am Ende kopiert.
#[derive(Default)]
struct Sammel<'a> {
    anschluesse: Vec<Pin<'a>>,
    leitungen: Vec<Id>,
    schienen: Vec<Id>,
    potenziale: Vec<&'a str>,
    unterbrechungen: Vec<&'a str>,
}

impl Sammel<'_> {
    /// Ein Anschluss ganz ohne Verbindung
    fn nur_ein_pin(&self) -> bool {
        self.anschluesse.len() == 1 && self.leitungen.is_empty() && self.schienen.is_empty()
    }
}

fn texte(namen: Vec<&str>) -> Vec<String> {
    namen.into_iter().map(str::to_string).collect()
}

fn anschluss((kennzeichen, pin): Pin) -> Anschluss {
    Anschluss {
        kennzeichen: kennzeichen.to_string(),
        pin: pin.to_string(),
    }
}

/// So heißt der Anschluss im Grundriss, wenn seine Nummer schon vergeben ist.
const GANZE_LEITUNG: &str = "Leitung";

/// Grundriss und Stromlaufplan auf einem Blatt: "-S3:1" meint dann den Kontakt.
/// Am einpoligen Symbol ist es die ganze Leitung, also "-S3:Leitung".
fn einpolige_benennen(pins: &mut [(Pin, Punkt)], einpolige: &[usize]) {
    if einpolige.is_empty() || einpolige.len() == pins.len() {
        return;
    }
    let mehrpolig: SchnellSet<Pin> = pins
        .iter()
        .enumerate()
        .filter(|(i, _)| einpolige.binary_search(i).is_err())
        .map(|(_, (pin, _))| *pin)
        .collect();
    for &i in einpolige {
        let (kennzeichen, _) = pins[i].0;
        if mehrpolig.contains(&pins[i].0) {
            pins[i].0 = (kennzeichen, GANZE_LEITUNG);
        }
    }
}

pub(super) fn berechnen(projekt: &Projekt, blatt: &Blatt) -> Netzliste {
    // Knoten 0..L = Leitungen, danach die Pins.
    let leitungen = &blatt.leitungen;
    let mut pins: Vec<(Pin, Punkt)> = Vec::new();
    // Unterbrechungspunkte: Pin-Index → Name (verbindet wie ein Potenzial)
    let mut unterbrechungen: Vec<(usize, &str)> = Vec::new();
    // Pins im Grundriss (einpolig), falls es welche gibt
    let mut einpolige: Vec<usize> = Vec::new();
    // Pins, die offen bleiben dürfen. Wechsler: erster Pin (gemeinsam) je Kontakt
    let mut darf_offen: Vec<usize> = Vec::new();
    let mut wechsler: Vec<usize> = Vec::new();
    for teil in &blatt.bauteile {
        if let Some(symbol) = projekt.symbole.get(&teil.symbol) {
            if symbol.art == SymbolArt::Unterbrechung && !symbol.pins.is_empty() {
                unterbrechungen.push((pins.len(), teil.kennzeichen.as_str()));
            }
            if symbol.einpolig {
                einpolige.extend(pins.len()..pins.len() + symbol.pins.len());
            }
            if symbol.art == SymbolArt::Wechsler {
                wechsler.extend((0..symbol.pins.len() / 3).map(|i| pins.len() + 3 * i));
            }
            for pin in &symbol.pins {
                if pin.darf_offen {
                    darf_offen.push(pins.len());
                }
                let anschluss = (teil.kennzeichen.as_str(), teil.pin_nummer(pin));
                pins.push((anschluss, teil.lage.anwenden(pin.position)));
            }
        }
    }
    einpolige_benennen(&mut pins, &einpolige);
    let schienen = &blatt.schienen;
    let s = schienen.len();
    // Ab hier: Pins beginnen bei Knoten l + s.
    let l0 = leitungen.len();
    let l = l0 + s;
    let mut gruppen = Gruppen::neu(l + pins.len());

    // Schienen mit gleichem Potenzial verbinden.
    for (i, a) in schienen.iter().enumerate() {
        for (j, b) in schienen.iter().enumerate().skip(i + 1) {
            if a.potenzial == b.potenzial {
                gruppen.verbinden(l0 + i, l0 + j);
            }
        }
    }
    // Unterbrechungspunkte mit gleichem Namen auf diesem Blatt verbinden
    let mut erste: SchnellMap<&str, usize> = SchnellMap::default();
    for (k, name) in &unterbrechungen {
        gruppen.verbinden(l + *erste.entry(name).or_insert(*k), l + k);
    }
    // Unterbrechungspunkt heißt wie eine Schiene: gehört dazu
    for (k, name) in &unterbrechungen {
        if let Some(i) = schienen.iter().position(|s| s.potenzial == *name) {
            gruppen.verbinden(l0 + i, l + k);
        }
    }
    // Pin auf einer Schiene
    for (k, (_, pos)) in pins.iter().enumerate() {
        for (i, schiene) in schienen.iter().enumerate() {
            let (a, b) = schiene.strecke();
            if auf_strecke(*pos, a, b) {
                gruppen.verbinden(l0 + i, l + k);
            }
        }
    }

    // Im Bauteil fest verbundene Pins (z. B. Abzweigdose)
    let mut start = 0;
    for teil in &blatt.bauteile {
        let Some(symbol) = projekt.symbole.get(&teil.symbol) else {
            continue;
        };
        let index = |nummer: &str| symbol.pins.iter().position(|p| p.nummer == nummer);
        for gruppe in &symbol.verbunden {
            let knoten: Vec<usize> = gruppe.iter().filter_map(|n| index(n)).collect();
            for paar in knoten.windows(2) {
                gruppen.verbinden(l + start + paar[0], l + start + paar[1]);
            }
        }
        start += symbol.pins.len();
    }

    // Pins nach Position: Pin-an-Pin und Leitungsende-an-Pin schnell finden.
    // Es reicht der erste Pin je Punkt, die anderen hängen schon an ihm.
    let mut pin_bei: SchnellMap<Punkt, usize> = SchnellMap::default();
    for (i, (_, pos)) in pins.iter().enumerate() {
        gruppen.verbinden(*pin_bei.entry(*pos).or_insert(l + i), l + i);
    }

    let strecken = leitungen
        .iter()
        .enumerate()
        .flat_map(|(i, l)| l.strecken().map(move |s| (s, i)));
    let strecken = StreckenIndex::neu(strecken);
    for (i, leitung) in leitungen.iter().enumerate() {
        for ende in leitung.enden() {
            // Leitungsende auf Pin
            if let Some(&k) = pin_bei.get(&ende) {
                gruppen.verbinden(i, k);
            }
            // Leitungsende auf einer anderen Leitung (Ecke oder T-Abzweig).
            for j in strecken.bei(ende) {
                gruppen.verbinden(i, j);
            }
            // Leitungsende auf einer Schiene
            for (k, schiene) in schienen.iter().enumerate() {
                let (a, b) = schiene.strecke();
                if auf_strecke(ende, a, b) {
                    gruppen.verbinden(i, l0 + k);
                }
            }
        }
    }

    // Gruppen einsammeln. Die Wurzel ist der kleinste Knoten: so stehen die
    // Gruppen immer in derselben Reihenfolge.
    let mut platz = vec![usize::MAX; l + pins.len()];
    let mut sammlung: Vec<Sammel> = Vec::new();
    for k in 0..platz.len() {
        let w = gruppen.wurzel(k);
        if w == k {
            platz[k] = sammlung.len();
            sammlung.push(Sammel::default());
        }
        let e = &mut sammlung[platz[w]];
        if k < l0 {
            e.leitungen.push(leitungen[k].id);
        } else if k < l {
            e.schienen.push(schienen[k - l0].id);
            e.potenziale.push(&schienen[k - l0].potenzial);
        } else {
            e.anschluesse.push(pins[k - l].0);
        }
    }
    for (k, name) in &unterbrechungen {
        let e = &mut sammlung[platz[gruppen.wurzel(l + k)]];
        if projekt.potenzial(name).is_some() {
            e.potenziale.push(name);
        } else {
            e.unterbrechungen.push(name);
        }
    }

    // Beim Wechsler reicht eine Seite: 11-14 benutzt, 12 frei
    let mut allein = |pin: usize| sammlung[platz[gruppen.wurzel(l + pin)]].nur_ein_pin();
    for k in wechsler {
        match [allein(k), allein(k + 1), allein(k + 2)] {
            [false, true, false] => darf_offen.push(k + 1),
            [false, false, true] => darf_offen.push(k + 2),
            _ => {}
        }
    }
    let darf_offen: SchnellSet<Pin> = darf_offen.into_iter().map(|k| pins[k].0).collect();

    let (mut offen, mut ungenutzt): (Vec<Pin>, Vec<Pin>) = Default::default();
    let mut netze: Vec<Sammel> = Vec::new();
    for mut n in sammlung {
        if n.anschluesse.is_empty() && n.leitungen.is_empty() {
            continue; // Schiene ohne Anschluss: kein Netz
        }
        if n.nur_ein_pin() {
            let erlaubt = darf_offen.contains(&n.anschluesse[0]);
            let liste = if erlaubt { &mut ungenutzt } else { &mut offen };
            liste.extend(n.anschluesse);
            continue;
        }
        n.anschluesse.sort_unstable();
        n.leitungen.sort_unstable();
        n.schienen.sort_unstable();
        for namen in [&mut n.potenziale, &mut n.unterbrechungen] {
            namen.sort_unstable();
            namen.dedup();
        }
        netze.push(n);
    }
    // Netze mit Anschlüssen zuerst, sortiert nach erstem Anschluss; reine Leitungsstücke danach.
    netze.sort_by(
        |a, b| match (a.anschluesse.first(), b.anschluesse.first()) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.leitungen.cmp(&b.leitungen),
        },
    );
    offen.sort_unstable();
    ungenutzt.sort_unstable();
    // Name: Potenzial (z. B. "L1"), sonst N1, N2, …
    // (N1, N2 … überspringen, wenn ein Potenzial oder Punkt schon so heißt)
    let vergeben: SchnellSet<&str> = netze
        .iter()
        .flat_map(|n| n.potenziale.iter().chain(&n.unterbrechungen).copied())
        .collect();
    let mut nr = 0;
    let netze = netze
        .into_iter()
        .map(|n| {
            let name = match (n.potenziale.as_slice(), n.unterbrechungen.as_slice()) {
                ([einzig], _) | ([], [einzig]) => einzig.to_string(),
                _ => loop {
                    nr += 1;
                    let name = format!("N{nr}");
                    if !vergeben.contains(name.as_str()) {
                        break name;
                    }
                },
            };
            Netz {
                name,
                anschluesse: n.anschluesse.into_iter().map(anschluss).collect(),
                leitungen: n.leitungen,
                potenziale: texte(n.potenziale),
                unterbrechungen: texte(n.unterbrechungen),
                schienen: n.schienen,
            }
        })
        .collect();
    Netzliste {
        netze,
        offene_pins: offen.into_iter().map(anschluss).collect(),
        ungenutzt: ungenutzt.into_iter().map(anschluss).collect(),
    }
}
