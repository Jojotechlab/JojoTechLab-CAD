//! Messen, wie schnell der Kern mit großen Plänen ist.
//!
//! cargo run --release -p ecad-cli --example messen -- [Blätter] [Strompfade je Blatt]
//!
//! Die Prüfsumme zeigt, ob das Ergebnis nach einer Optimierung gleich geblieben ist.

use std::fmt::Debug;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

use ecad_core::Projekt;

/// Einmal ausführen, Zeit und Prüfsumme des Ergebnisses ausgeben.
fn messen<T: Debug>(name: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let ergebnis = f();
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut h = DefaultHasher::new();
    format!("{ergebnis:?}").hash(&mut h);
    println!("{name:<28}{ms:>10.2} ms   {:016x}", h.finish());
    ergebnis
}

fn verweise(p: &Projekt, blatt: ecad_core::Id) -> Vec<String> {
    let geraete = ecad_core::Geraete::neu(p);
    p.blatt(blatt)
        .into_iter()
        .flat_map(|b| &b.bauteile)
        .map(|t| {
            let spiegel = geraete.kontaktspiegel(t.id);
            format!("{} {spiegel:?}", geraete.querverweis(t.id))
        })
        .collect()
}

fn main() {
    let zahl = |n: usize, sonst: usize| {
        let text = std::env::args().nth(n);
        text.and_then(|t| t.parse().ok()).unwrap_or(sonst)
    };
    let (blaetter, pfade) = (zahl(1, 100), zahl(2, 38));
    println!("{blaetter} Blätter mit je {pfade} Strompfaden");
    let mut p = messen("Plan bauen", || {
        ecad_lib::messplan::grosser_plan(blaetter, pfade)
    });
    // Je Blatt ein Kabel von der Klemmenleiste zur ersten Leuchte (höchstens 50)
    for b in 1..=blaetter.min(50) {
        p.kabel.push(ecad_core::Kabel {
            kennzeichen: format!("-W{b}"),
            typ: "ÖLFLEX 3G1,5".into(),
            von: format!("-X{b}"),
            nach: format!("-P{}", b * 1000 + 1),
            laenge: String::new(),
        });
    }
    let blatt = p.blaetter[p.blaetter.len() / 2].id;

    println!("-- bei jeder Änderung (auch bei jedem Schritt beim Ziehen)");
    messen("Netzliste (1 Blatt)", || ecad_core::netzliste(&p, blatt));
    messen("Kurzschluss (Projekt)", || ecad_core::verbund::pruefen(&p));
    messen("Haus-Regeln", || modul_haus::pruefregeln::pruefen(&p));
    messen("Potenziale", || ecad_core::potenzial_anschluesse(&p));
    messen("Schienen-Verweise", || {
        ecad_core::schienen_verweise(&p, blatt)
    });
    messen("Verbindungspunkte", || {
        ecad_core::verzweigung::verbindungspunkte(&p, blatt)
    });
    messen("Querverweise (1 Blatt)", || verweise(&p, blatt));
    messen("Klemmenleisten", || ecad_core::klemmenleisten(&p));

    println!("-- Datei und Verlauf");
    let text = messen("Speichern (als Text)", || ecad_format::als_text(&p));
    messen("Laden (aus Text)", || {
        ecad_format::aus_text(&text).expect("Messplan ist gültig")
    });
    messen("Rückgängig-Schritt merken", || p.clone());

    println!("-- Berichte");
    messen("Prüfen (alles)", || ecad_cli::pruefen::pruefen(&p));
    messen("Querverweise (alle)", || {
        modul_schrank::querverweise::uebersicht(&p)
    });
    messen("Klemmenplan", || modul_schrank::klemmen::klemmenplan(&p));
    messen("Kabelplan", || modul_schrank::kabel::als_csv(&p));
    messen("Verdrahtungsliste", || {
        modul_schrank::leitungen::verdrahtungsliste(&p)
    });
    messen("Betriebsmittel prüfen", || modul_schrank::bmk::pruefen(&p));
    messen("Stückliste", || ecad_core::stueckliste::stueckliste(&p));
}
