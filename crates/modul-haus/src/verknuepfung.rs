//! Grundriss und Stromlaufplan verknüpfen: Welches Gerät steht wo, was fehlt?
//!
//! ```text
//!  Gerät  Art             Grundriss  Stromlaufplan  Stand
//!  -E2    Leuchte         4.C1       8.D3           verknüpft
//!  -X4    Steckdose 2-f.  4.B1       –              fehlt im Stromlaufplan
//!  -UV1   Verteiler       4.B2       –              nicht nötig
//! ```
//!
//! Verknüpft wird nur über das gleiche Kennzeichen, Klemmen "-X2:1" gehören zur
//! Dose "-X2". Leitungen zeichnet hier niemand von selbst: Welcher Schalter welche
//! Leuchte schaltet, steht nicht im Grundriss.

use std::collections::{BTreeMap, BTreeSet};

use ecad_core::stueckliste::{csv, natuerlich};
use ecad_core::{Bauteil, Fehler, Geraete, Id, Lage, Projekt, geraet_von};

use crate::stromlaufplan::{STROMLAUFPLAN, einpolig, mehrpolig, stromlaufplan_symbole};
use crate::symbole::PALETTE;

/// Wo ein Teil steht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platz {
    pub teil: Id,
    pub blatt: Id,
    /// Adresse, z. B. "4.B2"
    pub ort: String,
}

/// Steht das Gerät in beiden Plänen?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    Verknuepft,
    /// Im Grundriss, aber (noch) nicht im Stromlaufplan
    FehltImStromlaufplan,
    /// Im Stromlaufplan, aber nicht im Grundriss
    FehltImGrundriss,
    /// Kommt ohne Gegenstück aus: Verteiler, Abzweigdose, eigene Symbole
    NichtNoetig,
}

impl Stand {
    pub fn name(self) -> &'static str {
        match self {
            Stand::Verknuepft => "verknüpft",
            Stand::FehltImStromlaufplan => "fehlt im Stromlaufplan",
            Stand::FehltImGrundriss => "fehlt im Grundriss",
            Stand::NichtNoetig => "nicht nötig",
        }
    }
}

/// Ein Gerät mit seinen Plätzen in beiden Plänen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geraet {
    pub kennzeichen: String,
    /// Was es ist, z. B. "Steckdose 2-fach"
    pub art: String,
    /// Raum im Grundriss ("" = keiner)
    pub raum: String,
    /// Stromkreis ("" = keiner)
    pub stromkreis: String,
    pub grundriss: Vec<Platz>,
    pub stromlaufplan: Vec<Platz>,
    pub stand: Stand,
    /// Was nicht zusammenpasst (leer = alles gut)
    pub hinweise: Vec<String>,
}

/// Name eines Symbols, wie er in den Leisten steht.
fn anzeige(symbol: &str) -> &str {
    let mut leisten = PALETTE.iter().chain(&STROMLAUFPLAN);
    let gefunden = leisten.find(|(name, _)| *name == symbol);
    gefunden.map_or(symbol, |(_, text)| *text)
}

/// Bauart, in beiden Plänen gleich: Zur Steckdose mit L, N, PE gehört "steckdose",
/// auch zur zweifachen. `None` = unbekanntes Symbol.
fn bauart(symbol: &str) -> Option<&'static str> {
    einpolig(mehrpolig(symbol).unwrap_or(symbol))
}

/// Symbol für den anderen Plan: vom Grundriss zum Stromlaufplan oder zurück.
/// `None` = dafür gibt es keins.
pub fn partner_symbol(projekt: &Projekt, teil: &Bauteil) -> Option<&'static str> {
    if projekt.ist_einpolig(teil) {
        mehrpolig(&teil.symbol)
    } else {
        einpolig(&teil.symbol)
    }
}

/// Alle Geräte der Hausinstallation, sortiert nach Kennzeichen.
///
/// Lampe, Taster und Klemme gibt es auch im Schaltschrank. Sie zählen nur auf
/// Blättern, die erkennbar zum Haus gehören.
pub fn uebersicht(projekt: &Projekt) -> Vec<Geraet> {
    let mut nach_name: BTreeMap<&str, [Vec<(usize, &Bauteil)>; 2]> = BTreeMap::new();
    let teile = || {
        let blaetter = projekt.blaetter.iter().enumerate();
        blaetter.flat_map(|(i, b)| b.bauteile.iter().map(move |t| (i, t)))
    };
    for (i, t) in teile().filter(|(_, t)| projekt.ist_einpolig(t)) {
        let name = geraet_von(&t.kennzeichen);
        nach_name.entry(name).or_default()[0].push((i, t));
    }
    let eigene: Vec<String> = stromlaufplan_symbole()
        .into_iter()
        .map(|s| s.name)
        .collect();
    let mehrpolige =
        || teile().filter(|(_, t)| !projekt.ist_einpolig(t) && !projekt.ist_unterbrechung(t));
    // Blätter mit Haus-Symbolen oder mit Geräten aus dem Grundriss
    let haus_blaetter: BTreeSet<usize> = mehrpolige()
        .filter(|(_, t)| {
            eigene.contains(&t.symbol) || nach_name.contains_key(geraet_von(&t.kennzeichen))
        })
        .map(|(i, _)| i)
        .collect();
    for (i, t) in mehrpolige() {
        let name = geraet_von(&t.kennzeichen);
        let haus = haus_blaetter.contains(&i) && einpolig(&t.symbol).is_some();
        // Klemmen ohne Dose sind eine gewöhnliche Klemmenleiste
        if nach_name.contains_key(name) || (haus && t.symbol != "klemme") {
            nach_name.entry(name).or_default()[1].push((i, t));
        }
    }
    let geraete = Geraete::neu(projekt);
    let mut liste: Vec<Geraet> = nach_name
        .into_iter()
        .map(|(name, plaene)| geraet(projekt, &geraete, name, plaene))
        .collect();
    liste.sort_by_cached_key(|g| natuerlich(&g.kennzeichen));
    liste
}

/// Eine Zeile der Übersicht aus den Teilen in [Grundriss, Stromlaufplan].
fn geraet(
    projekt: &Projekt,
    geraete: &Geraete,
    name: &str,
    [grundriss, stromlaufplan]: [Vec<(usize, &Bauteil)>; 2],
) -> Geraet {
    let erstes = grundriss.first().or(stromlaufplan.first());
    let stand = match (grundriss.first(), stromlaufplan.first()) {
        (Some(_), Some(_)) => Stand::Verknuepft,
        (None, _) => Stand::FehltImGrundriss,
        (Some((_, t)), None) => match mehrpolig(&t.symbol) {
            None | Some("klemme") => Stand::NichtNoetig,
            Some(_) => Stand::FehltImStromlaufplan,
        },
    };
    let raum = grundriss.first().and_then(|(i, t)| {
        let blatt = projekt.blaetter[*i].id;
        projekt.raum_bei(blatt, t.lage.position)
    });
    let kreise = |teile: &[(usize, &Bauteil)]| -> BTreeSet<String> {
        let namen = teile.iter().filter_map(|(_, t)| t.stromkreis.clone());
        namen.collect()
    };
    let (kreis_g, kreis_s) = (kreise(&grundriss), kreise(&stromlaufplan));
    let mut hinweise = Vec::new();
    if let Some((_, g)) = grundriss.first() {
        // Je Symbol einmal melden, nicht je Klemme
        let symbole: BTreeSet<&str> = stromlaufplan
            .iter()
            .map(|(_, t)| t.symbol.as_str())
            .collect();
        for s in symbole {
            let (a, b) = (bauart(&g.symbol), bauart(s));
            if a.is_some() && b.is_some() && a != b {
                hinweise.push(format!(
                    "im Grundriss \"{}\", im Stromlaufplan \"{}\"",
                    anzeige(&g.symbol),
                    anzeige(s)
                ));
            }
        }
    }
    if !kreis_g.is_empty() && !kreis_s.is_empty() && kreis_g != kreis_s {
        let text = |k: &BTreeSet<String>| k.iter().cloned().collect::<Vec<_>>().join(", ");
        hinweise.push(format!(
            "Stromkreis {} im Grundriss, {} im Stromlaufplan",
            text(&kreis_g),
            text(&kreis_s)
        ));
    }
    let plaetze = |teile: &[(usize, &Bauteil)]| -> Vec<Platz> {
        let platz = |(i, t): &(usize, &Bauteil)| Platz {
            teil: t.id,
            blatt: projekt.blaetter[*i].id,
            ort: geraete.ort(t.id).unwrap_or_default(),
        };
        teile.iter().map(platz).collect()
    };
    Geraet {
        kennzeichen: name.to_string(),
        art: erstes.map_or(String::new(), |(_, t)| anzeige(&t.symbol).to_string()),
        raum: raum.map(|r| r.name.clone()).unwrap_or_default(),
        stromkreis: kreis_g
            .into_iter()
            .chain(kreis_s)
            .next()
            .unwrap_or_default(),
        grundriss: plaetze(&grundriss),
        stromlaufplan: plaetze(&stromlaufplan),
        stand,
        hinweise,
    }
}

/// Geräte aus dem anderen Plan, die noch allein sind und zu `teil` passen.
/// Für "verknüpfen mit …": Danach heißt `teil` genauso.
pub fn freie_partner(projekt: &Projekt, teil: &Bauteil) -> Vec<String> {
    let Some(art) = bauart(&teil.symbol) else {
        return Vec::new();
    };
    let im_grundriss = projekt.ist_einpolig(teil);
    let passt = |g: &Geraet| {
        let (allein, gegenueber) = if im_grundriss {
            (g.grundriss.is_empty(), g.stromlaufplan.first())
        } else {
            (g.stromlaufplan.is_empty(), g.grundriss.first())
        };
        let dort = gegenueber.and_then(|p| projekt.bauteil_nach_id(p.teil));
        allein && dort.is_some_and(|t| bauart(&t.symbol) == Some(art))
    };
    let alle = uebersicht(projekt).into_iter();
    alle.filter(passt).map(|g| g.kennzeichen).collect()
}

/// Das Gerät von `teil` in den anderen Plan setzen: gleiches Kennzeichen, gleicher
/// Stromkreis. Zu einer Dose kommt die nächste freie Klemme.
pub fn einsetzen(projekt: &mut Projekt, teil: Id, blatt: Id, lage: Lage) -> Result<Id, Fehler> {
    let t = projekt.bauteil_nach_id(teil);
    let t = t.ok_or(Fehler::BauteilUnbekannt(teil))?;
    let symbol = partner_symbol(projekt, t);
    let symbol = symbol.ok_or_else(|| Fehler::SymbolUnbekannt(t.symbol.clone()))?;
    let geraet = geraet_von(&t.kennzeichen);
    let name = if symbol == "klemme" {
        projekt.naechste_klemme(Some(geraet))
    } else {
        geraet.to_string()
    };
    symbol_holen(projekt, symbol);
    projekt.bauteil_setzen(blatt, symbol, name, lage)
}

/// Fehlt das Symbol im Projekt (alte Datei), die eingebauten dazuholen.
pub(crate) fn symbol_holen(projekt: &mut Projekt, name: &str) {
    if !projekt.symbole.contains_key(name) {
        crate::symbole_hinzufuegen(projekt);
        let mut grund = ecad_lib::grundsymbole().into_iter();
        if let Some(s) = grund.find(|s| s.name == name) {
            // Name ist frei, daher kann das nicht fehlschlagen
            let _ = projekt.symbol_hinzufuegen(s);
        }
    }
}

/// Für die Prüfung: (Blattnummer, Warnung?, Text). Erst wenn mindestens ein Gerät
/// verknüpft ist: Ein Grundriss allein ist auch ein fertiger Plan.
pub fn pruefen(projekt: &Projekt) -> Vec<(Option<usize>, bool, String)> {
    let liste = uebersicht(projekt);
    let mut befunde = Vec::new();
    if !liste.iter().any(|g| g.stand == Stand::Verknuepft) {
        return befunde;
    }
    for g in &liste {
        let blatt = g.stromlaufplan.first().or(g.grundriss.first());
        let nummer = blatt.and_then(|p| projekt.blatt_nummer(p.blatt));
        for h in &g.hinweise {
            befunde.push((nummer, true, format!("{}: {h}", g.kennzeichen)));
        }
    }
    for (stand, text) in [
        (Stand::FehltImStromlaufplan, "Fehlt im Stromlaufplan"),
        (Stand::FehltImGrundriss, "Fehlt im Grundriss"),
    ] {
        let namen: Vec<&str> = liste
            .iter()
            .filter(|g| g.stand == stand)
            .map(|g| g.kennzeichen.as_str())
            .collect();
        if !namen.is_empty() {
            befunde.push((None, false, format!("{text}: {}", namen.join(", "))));
        }
    }
    befunde
}

/// Adressen als Text, z. B. "8.B2, 8.B3".
pub fn orte(plaetze: &[Platz]) -> String {
    let mut orte: Vec<&str> = plaetze.iter().map(|p| p.ort.as_str()).collect();
    orte.dedup();
    orte.join(", ")
}

fn zellen(g: &Geraet) -> [String; 8] {
    [
        g.kennzeichen.clone(),
        g.art.clone(),
        g.raum.clone(),
        g.stromkreis.clone(),
        orte(&g.grundriss),
        orte(&g.stromlaufplan),
        g.stand.name().to_string(),
        g.hinweise.join("; "),
    ]
}

const KOPF: [&str; 8] = [
    "Kennzeichen",
    "Art",
    "Raum",
    "Stromkreis",
    "Grundriss",
    "Stromlaufplan",
    "Stand",
    "Hinweis",
];

/// Übersicht als Text-Tabelle.
pub fn als_text(projekt: &Projekt) -> String {
    let liste = uebersicht(projekt);
    if liste.is_empty() {
        return "Noch keine Geräte im Grundriss.\n".into();
    }
    let zeile = |z: &[String; 8]| {
        let leer = |s: &String| {
            if s.is_empty() {
                "–".into()
            } else {
                s.clone()
            }
        };
        let [k, a, r, s, g, p, stand, h] = z.each_ref().map(leer);
        let h = if h == "–" {
            String::new()
        } else {
            format!("  ({h})")
        };
        format!("{k:<12} {a:<29} {r:<14} {s:<10} {g:<10} {p:<13} {stand}{h}\n")
    };
    let mut kopf = KOPF.map(String::from);
    kopf[7].clear();
    let mut t = zeile(&kopf);
    liste.iter().for_each(|g| t.push_str(&zeile(&zellen(g))));
    let anzahl = |s: Stand| liste.iter().filter(|g| g.stand == s).count();
    t.push_str(&format!(
        "\n{} verknüpft, {} fehlen im Stromlaufplan, {} fehlen im Grundriss\n",
        anzahl(Stand::Verknuepft),
        anzahl(Stand::FehltImStromlaufplan),
        anzahl(Stand::FehltImGrundriss)
    ));
    t
}

/// Übersicht als CSV (Trennzeichen ;) für Excel/LibreOffice.
pub fn als_csv(projekt: &Projekt) -> String {
    let zeilen: Vec<Vec<String>> = uebersicht(projekt)
        .iter()
        .map(|g| zellen(g).to_vec())
        .collect();
    csv(&KOPF, &zeilen)
}

#[cfg(test)]
mod tests;
