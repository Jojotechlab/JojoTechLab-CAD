//! Tests der Befehle über die Argumente (wie auf der Kommandozeile).

use super::*;

fn rufe(args: &[&str]) -> Ausgabe {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    ausfuehren(&args)
}

#[test]
fn hilfe_und_version() {
    assert!(rufe(&[]).text.contains("LESEN UND PRÜFEN"));
    assert_eq!(
        rufe(&["--version"]).text,
        format!("ecad {}\n", ecad_core::VERSION)
    );
}

#[test]
fn pruefen_mit_kaputter_datei() {
    let o = std::env::temp_dir().join(format!("ecad-cli-kaputt-{}", std::process::id()));
    std::fs::create_dir_all(&o).unwrap();
    let datei = o.join("plan.json");
    let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
    // Zweites Teil -S1 mit gleichen Pins: Datei ist widersprüchlich
    let mut doppelt = p.blaetter[0].bauteile[0].clone();
    doppelt.id = ecad_core::Id(p.naechste_id);
    p.naechste_id += 1;
    p.blaetter[0].bauteile.push(doppelt);
    std::fs::write(&datei, ecad_format::als_text(&p)).unwrap();
    let aus = rufe(&["pruefen", datei.to_str().unwrap()]);
    assert_eq!(aus.code, CODE_PLANFEHLER, "{}", aus.text);
    assert!(aus.text.contains("FEHLER"), "{}", aus.text);
    // Gesunder Plan: Code 0
    let (p, _) = ecad_lib::beispiel::schalter_lampe();
    std::fs::write(&datei, ecad_format::als_text(&p)).unwrap();
    assert_eq!(
        rufe(&["pruefen", "--json", datei.to_str().unwrap()]).code,
        CODE_OK
    );
}

#[test]
fn probe_schreibt_bei_keinem_befehl() {
    let o = std::env::temp_dir().join(format!("ecad-cli-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).unwrap();
    let pfad = |n: &str| o.join(n).to_str().unwrap().to_string();
    let (plan, neu, ziel, sym) = (pfad("p.json"), pfad("n.json"), pfad("ziel"), pfad("s"));
    let sym = sym + ".kicad_sym";
    std::fs::write(
        &sym,
        r#"(kicad_symbol_lib (version 20241209) (generator "test")
  (symbol "Teil" (property "Reference" "R" (at 0 0 0))
    (symbol "Teil_1_1"
      (pin passive line (at 0 5.08 270) (length 2.54) (name "~") (number "1")))))"#,
    )
    .unwrap();
    // Plan mit Kabel, absichtlich nicht sauber formatiert
    rufe(&["neu", &plan]);
    rufe(&["kabel-neu", &plan, "-W1", "3G1,5", "-X1", "-E1"]);
    let text = std::fs::read_to_string(&plan).unwrap() + "\n";
    std::fs::write(&plan, &text).unwrap();
    let faelle: &[&[&str]] = &[
        &["neu", &neu],
        &["umbenennen", &plan, "-K1", "-K7"],
        &["kicad", &plan, &sym],
        &["formatieren", &plan],
        &["nummerieren", &plan],
        &["anlage-ort", &plan, "1", "A1", "S1"],
        &["kabel-neu", &plan, "-W2", "3G1,5", "-X1", "-E1"],
        &["anschluss-nummer", &plan, "-S1:13", "23"],
        &["klemme-funktion", &plan, "-X1:2", "Lüfter"],
        &["wert", &plan, "-K1", "24 V"],
        &["kabel-loeschen", &plan, "-W1"],
        &["leitungen-beschriften", &plan],
        &["aufbau-auto", &plan],
        &["querverweise-zuruecksetzen", &plan],
        &["blatt-kopieren", &plan, "2"],
        &["symbole-erneuern", &plan],
        &["blatt-verschieben", &plan, "3", "1"],
        &["blatt-loeschen", &plan, "1"],
    ];
    for f in faelle {
        let mut args = f.to_vec();
        args.push("--probe");
        let aus = rufe(&args);
        assert_eq!(aus.code, CODE_OK, "{f:?}: {}", aus.text);
        assert_eq!(std::fs::read_to_string(&plan).unwrap(), text, "{f:?}");
    }
    assert!(!Path::new(&neu).exists());
    // Eigene Ausgabe-Dateien: klare Absage statt heimlich schreiben
    for f in [
        &["pdf", &plan, &ziel][..],
        &["gerber", &plan, &ziel],
        &["kicad-pcb", &plan, &ziel],
        &["step", &plan, &ziel],
        &["bericht", &plan, &ziel],
        &["csv", &plan, "klemmen", &ziel],
        &["db-neu", &ziel],
    ] {
        let mut args = f.to_vec();
        args.push("--probe");
        let aus = rufe(&args);
        assert_eq!(aus.code, CODE_AUFRUF, "{f:?}");
        assert!(aus.text.contains("--probe"), "{}", aus.text);
    }
    assert!(!Path::new(&ziel).exists());
    std::fs::remove_dir_all(&o).unwrap();
}

#[test]
fn falscher_aufruf() {
    assert_eq!(rufe(&["quatsch"]).code, CODE_AUFRUF);
    assert_eq!(rufe(&["info"]).code, CODE_AUFRUF);
    assert_eq!(rufe(&["info", "a", "b"]).code, CODE_AUFRUF);
    assert_eq!(rufe(&["info", "--bunt", "a"]).code, CODE_AUFRUF);
    let aus = rufe(&["info", "/gibt/es/nicht.json"]);
    assert_eq!(aus.code, CODE_AUFRUF);
    assert!(
        aus.text.starts_with("Fehler: /gibt/es/nicht.json"),
        "{}",
        aus.text
    );
}
