//! Luftlinien: kürzeste noch fehlende Verbindungen zwischen Pads eines Netzes.
//!
//! Pads, die schon über Leiterbahnen/Vias verbunden sind, zählen als eine
//! Gruppe. Dann werden die Gruppen eines Netzes mit den kürzesten Linien
//! verbunden. Fertig geroutetes Netz = keine Luftlinie mehr.

use std::collections::BTreeMap;

use ecad_core::schnell::SchnellMap;
use ecad_core::{Platine, Punkt};

use crate::kupfer::{Element, Kupfer, kupfer};

/// Eine noch offene Verbindung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Luftlinie {
    pub netz: String,
    pub von: Punkt,
    pub nach: Punkt,
}

/// Abstand zum Quadrat (ganze Zahlen, ohne Rundung).
fn abstand2(a: Punkt, b: Punkt) -> i128 {
    let dx = (a.x.0 - b.x.0) as i128;
    let dy = (a.y.0 - b.y.0) as i128;
    dx * dx + dy * dy
}

/// Luftlinien aller Netze, sortiert nach Netzname.
pub fn luftlinien(platine: &Platine) -> Vec<Luftlinie> {
    luftlinien_mit(platine, &kupfer(platine))
}

/// Wie `luftlinien`, mit schon berechnetem Kupfer.
pub fn luftlinien_mit(platine: &Platine, k: &Kupfer) -> Vec<Luftlinie> {
    // Pads stehen in `elemente` vorne: Gruppe je (Teil, Pad)
    let gruppen: SchnellMap<Element, usize> = k
        .elemente
        .iter()
        .copied()
        .zip(k.gruppe.iter().copied())
        .take_while(|(e, _)| matches!(e, Element::Pad(..)))
        .collect();
    // Netz → Pads (Position, Kupfer-Gruppe)
    let mut netze: BTreeMap<&str, Vec<(Punkt, usize)>> = BTreeMap::new();
    for (ti, t) in platine.teile.iter().enumerate() {
        let Some(fp) = platine.footprint_von(t) else {
            continue;
        };
        for (pi, pad) in fp.pads.iter().enumerate() {
            let Some(netz) = t.netze.get(&pad.nummer) else {
                continue;
            };
            let gruppe = gruppen.get(&Element::Pad(ti, pi)).copied();
            let gruppe = gruppe.unwrap_or(usize::MAX);
            netze
                .entry(netz)
                .or_default()
                .push((t.lage.anwenden(pad.position), gruppe));
        }
    }
    let mut linien = Vec::new();
    for (netz, pads) in netze {
        for (i, j) in kuerzeste(&pads) {
            if pads[i].0 != pads[j].0 {
                linien.push(Luftlinie {
                    netz: netz.to_string(),
                    von: pads[i].0,
                    nach: pads[j].0,
                });
            }
        }
    }
    linien
}

/// Kürzeste Linien, die alle Pads (Position, Kupfer-Gruppe) verbinden. Pads
/// einer Gruppe hängen schon zusammen. Ergebnis (i < j), kürzeste zuerst.
///
/// Verfahren nach Prim: bei Pad 0 anfangen und immer das nächste Pad dazu
/// nehmen. Dafür muss man nicht alle Paare sortieren (bei Masse sehr viele).
fn kuerzeste(pads: &[(Punkt, usize)]) -> Vec<(usize, usize)> {
    // Beste Linie vom Verbundenen zu jedem Pad: (Länge², i, j)
    let mut beste = vec![(i128::MAX, 0, 0); pads.len()];
    let mut fertig = vec![false; pads.len()];
    let mut nach_gruppe: SchnellMap<usize, Vec<usize>> = SchnellMap::default();
    for (i, (_, g)) in pads.iter().enumerate() {
        nach_gruppe.entry(*g).or_default().push(i);
    }
    let mut linien = Vec::new();
    let mut naechstes = (!pads.is_empty()).then_some(0);
    while let Some(k) = naechstes {
        // Pad mit seiner ganzen Gruppe aufnehmen
        let gruppe = match pads[k].1 {
            usize::MAX => vec![k],
            g => nach_gruppe.remove(&g).unwrap_or_default(),
        };
        for &m in &gruppe {
            fertig[m] = true;
        }
        for m in gruppe {
            for i in (0..pads.len()).filter(|i| !fertig[*i]) {
                let linie = (abstand2(pads[m].0, pads[i].0), m.min(i), m.max(i));
                beste[i] = beste[i].min(linie);
            }
        }
        naechstes = (0..pads.len())
            .filter(|i| !fertig[*i])
            .min_by_key(|i| beste[*i]);
        linien.extend(naechstes.map(|i| beste[i]));
    }
    linien.sort_unstable();
    linien.into_iter().map(|(_, i, j)| (i, j)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netze_gruppen::Gruppen;

    /// Einfaches Verfahren (Kruskal): alle Paare sortieren.
    fn alle_paare(pads: &[(Punkt, usize)]) -> Vec<(usize, usize)> {
        let mut g = Gruppen::neu(pads.len());
        let mut kanten = Vec::new();
        for i in 0..pads.len() {
            for j in i + 1..pads.len() {
                if pads[i].1 == pads[j].1 && pads[i].1 != usize::MAX {
                    g.verbinden(i, j);
                }
                kanten.push((abstand2(pads[i].0, pads[j].0), i, j));
            }
        }
        kanten.sort();
        kanten.retain(|(_, i, j)| g.verbinden(*i, *j));
        kanten.into_iter().map(|(_, i, j)| (i, j)).collect()
    }

    #[test]
    fn gleiche_linien_wie_mit_allen_paaren() {
        // Raster mit vielen gleich langen Abständen, dazu Gruppen
        for n in 0..40_i64 {
            for gruppen in [1, 3, 1000] {
                let pads: Vec<(Punkt, usize)> = (0..n)
                    .map(|i| {
                        let p = Punkt::mm(i * 7 % 5, i * 11 % 6);
                        let g = (i * 5 % gruppen) as usize;
                        (p, if i % 9 == 4 { usize::MAX } else { g })
                    })
                    .collect();
                assert_eq!(kuerzeste(&pads), alle_paare(&pads), "{n} {gruppen}");
            }
        }
    }
}
