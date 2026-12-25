//! Blattformat (Vorlage) setzen und Potenzialschienen daran anpassen.
//!
//! Oberste Regel: Die Schaltung bleibt gleich. Passt eine Schiene nicht aufs
//! neue Blatt, ohne Verbindungen zu ändern, bleibt sie, wo sie ist.

use super::bauteile::{ende_ziehen, vereinfachen};
use super::*;
use crate::formblatt::anpassen as formblatt_anpassen;
use crate::rahmen::Rechteck;

/// Raster, auf dem Schienen liegen (wie in der Oberfläche).
const RASTER: Laenge = Laenge(2_500_000);

impl Projekt {
    /// Vorlage (Blattformat), die für ein Blatt gilt: eigene oder die des Projekts.
    pub fn format_von(&self, id: Id) -> Blattformat {
        self.blatt(id)
            .and_then(|b| b.vorlage)
            .unwrap_or(self.blattformat)
    }

    /// Vorlage setzen: nur für ein Blatt, oder für das Projekt und alle Blätter.
    /// Die Potenzialschienen werden an das neue Format angepasst.
    pub fn vorlage_setzen(
        &mut self,
        id: Id,
        format: Blattformat,
        alle_blaetter: bool,
    ) -> Result<(), Fehler> {
        self.blatt_mut(id)?; // prüfen, ob es das Blatt gibt
        let vorher: Vec<(Id, Blattformat)> = self
            .blaetter
            .iter()
            .map(|b| (b.id, b.vorlage.unwrap_or(self.blattformat)))
            .collect();
        if alle_blaetter {
            let alt = std::mem::replace(&mut self.blattformat, format);
            if let Some(f) = &mut self.formblatt {
                formblatt_anpassen(f, &alt, &format);
            }
            for b in &mut self.blaetter {
                // Selbst gezeichnetes Formblatt passt nur zu seinem Papier: so lassen
                b.vorlage = if b.id != id && b.formblatt.is_some() {
                    Some(b.vorlage.unwrap_or(alt))
                } else {
                    None
                };
            }
        } else {
            let projekt_format = self.blattformat;
            // Gleiches Format, aber das Projekt hat ein gezeichnetes Formblatt:
            // merken, dass dieses Blatt eigenständig ist
            let eigen = format != projekt_format || self.formblatt.is_some();
            let b = self.blatt_mut(id)?;
            let alt = b.vorlage.unwrap_or(projekt_format);
            b.vorlage = eigen.then_some(format);
            if let Some(f) = &mut b.formblatt {
                formblatt_anpassen(f, &alt, &format);
            }
        }
        for (blatt, alt) in vorher {
            let neu = self.format_von(blatt);
            if neu != alt {
                self.schienen_anpassen(blatt, &alt, &neu);
            }
        }
        Ok(())
    }

    /// Schienen, die (teilweise) außerhalb des Zeichenbereichs liegen.
    pub fn schienen_ausserhalb(&self, blatt: Id) -> usize {
        let r = self.format_von(blatt).zeichenbereich();
        self.blatt(blatt).map_or(0, |b| {
            b.schienen
                .iter()
                .filter(|s| {
                    let (a, e) = s.strecke();
                    !r.enthaelt(a) || !r.enthaelt(e)
                })
                .count()
        })
    }

    fn schienen_anpassen(&mut self, id: Id, alt: &Blattformat, neu: &Blattformat) {
        let Some(original) = self.blatt(id).cloned() else {
            return;
        };
        if original.schienen.is_empty() {
            return;
        }
        let netze = self.verbindungen(id);
        // Erst mit Höhe, sonst nur die Länge, sonst gar nicht
        for mit_hoehe in [true, false] {
            if mit_hoehe && !self.schienen_hochholen(id, alt, neu) {
                continue;
            }
            self.schienen_laenge(id, alt.zeichenbereich(), neu.zeichenbereich());
            if self.verbindungen(id) == netze {
                return;
            }
            if let Ok(b) = self.blatt_mut(id) {
                *b = original.clone();
            }
        }
    }

    /// Schienen über die neue Breite ziehen. Angeschlossenes bleibt angeschlossen.
    fn schienen_laenge(&mut self, id: Id, alt: Rechteck, neu: Rechteck) {
        let Some(blatt) = self.blatt(id) else {
            return;
        };
        // Punkte, die an einer Schiene hängen können: Leitungsenden und Pins
        let mut punkte: Vec<Punkt> = blatt
            .leitungen
            .iter()
            .flat_map(|l| [l.punkte.first(), l.punkte.last()])
            .flatten()
            .copied()
            .collect();
        for t in &blatt.bauteile {
            punkte.extend(self.pin_punkte(t.id));
        }
        let Ok(blatt) = self.blatt_mut(id) else {
            return;
        };
        for s in &mut blatt.schienen {
            let angeschlossen: Vec<Laenge> = punkte
                .iter()
                .filter(|p| p.y == s.y && p.x >= s.von && p.x <= s.bis)
                .map(|p| p.x)
                .collect();
            let links = angeschlossen.iter().min().copied();
            let rechts = angeschlossen.iter().max().copied();
            // Ging die Schiene bis zum Rand, geht sie wieder bis zum Rand
            if s.von <= alt.min.x || s.von < neu.min.x {
                s.von = links.map_or(neu.min.x, |x| x.min(neu.min.x));
            }
            if s.bis >= alt.max.x || s.bis > neu.max.x {
                s.bis = rechts.map_or(neu.max.x, |x| x.max(neu.max.x));
            }
        }
    }

    /// Liegen untere Schienen (N, PE) jetzt unter dem Blatt, alle unteren
    /// gemeinsam nach oben holen: gleicher Abstand zum Schriftfeld wie vorher.
    /// `false` = nicht nötig oder nicht möglich (dann ist das Blatt unverändert).
    fn schienen_hochholen(&mut self, id: Id, alt: &Blattformat, neu: &Blattformat) -> bool {
        let (ra, rn) = (alt.zeichenbereich(), neu.zeichenbereich());
        let Ok(blatt) = self.blatt_mut(id) else {
            return false;
        };
        if !blatt.schienen.iter().any(|s| s.y > rn.max.y) {
            return false;
        }
        let mitte = Laenge((ra.min.y.0 + ra.max.y.0) / 2);
        let weg = Schriftfeld::bereich(neu).min.y - Schriftfeld::bereich(alt).min.y;
        let weg = weg.auf_raster(RASTER);
        let oben = blatt.schienen.iter().filter(|s| s.y <= mitte).map(|s| s.y);
        let grenze = oben.max().unwrap_or(rn.min.y);
        let mut kopie = blatt.clone();
        for l in &mut kopie.leitungen {
            let n = l.punkte.len();
            let haengt = |p: Punkt| {
                blatt
                    .schienen
                    .iter()
                    .any(|s| s.y > mitte && p.y == s.y && p.x >= s.von && p.x <= s.bis)
            };
            let (anfang, ende) = (haengt(l.punkte[0]), haengt(l.punkte[n - 1]));
            if ende && !enden_verschieben(&mut l.punkte, weg) {
                return false;
            }
            if anfang {
                l.punkte.reverse();
                let ok = enden_verschieben(&mut l.punkte, weg);
                l.punkte.reverse();
                if !ok {
                    return false;
                }
            }
            if anfang || ende {
                l.punkte = vereinfachen(&l.punkte);
                if l.punkte.len() < 2 {
                    return false;
                }
            }
        }
        for s in kopie.schienen.iter_mut().filter(|s| s.y > mitte) {
            s.y = s.y + weg;
            if s.y <= grenze || s.y > rn.max.y {
                return false;
            }
        }
        *blatt = kopie;
        true
    }

    /// Wer ist auf dem Blatt womit verbunden (ohne Leitungen und Netznamen)?
    pub(super) fn verbindungen(&self, id: Id) -> Vec<(Vec<crate::Anschluss>, Vec<String>)> {
        let mut v: Vec<_> = crate::netzliste(self, id)
            .unwrap_or_default()
            .netze
            .into_iter()
            .map(|n| (n.anschluesse.clone(), n.namen()))
            .filter(|(a, namen)| a.len() + namen.len() > 1)
            .collect();
        v.sort();
        v
    }
}

/// Letzten Punkt (hängt an einer Schiene) senkrecht mitnehmen. `false`, wenn die
/// Leitung dadurch auf die andere Seite käme, also z. B. über ein Bauteil liefe.
fn enden_verschieben(punkte: &mut Vec<Punkt>, weg: Laenge) -> bool {
    let n = punkte.len();
    let (nachbar, alt) = (punkte[n - 2], punkte[n - 1]);
    let neu = Punkt::neu(alt.x, alt.y + weg);
    if (nachbar.y < alt.y) != (nachbar.y < neu.y) || nachbar.y == neu.y || nachbar.y == alt.y {
        return false;
    }
    *punkte = ende_ziehen(punkte, neu);
    true
}
