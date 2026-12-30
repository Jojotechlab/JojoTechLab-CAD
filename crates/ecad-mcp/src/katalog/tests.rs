//! Tests des Befehls-Katalogs.

use super::*;

#[test]
fn namen_eindeutig() {
    for (i, a) in KATALOG.iter().enumerate() {
        assert!(
            KATALOG[i + 1..].iter().all(|b| b.name != a.name),
            "{}",
            a.name
        );
    }
}

#[test]
fn alle_befehle_kennt_ecad() {
    // Jeder Katalog-Befehl steht auch in der ecad-Hilfe
    for b in KATALOG {
        assert!(
            ecad_cli::HILFE.contains(&format!("ecad {}", b.name)),
            "{}",
            b.name
        );
    }
}

#[test]
fn suche_filtert() {
    let alle = suchen("").as_array().unwrap().len();
    assert_eq!(alle, KATALOG.len());
    let kabel = suchen("kabel");
    assert!(kabel.as_array().unwrap().len() >= 3);
    assert!(
        suchen("ändern")
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["art"] == "ändern")
    );
}

#[test]
fn argumente_pruefen() {
    let u = finden("umbenennen").unwrap();
    let a = argumente(
        u,
        Some("p.json".into()),
        &["-K1".into(), "-K2".into()],
        true,
    );
    // umbenennen kennt kein --json: wird weggelassen
    assert_eq!(a.unwrap(), ["umbenennen", "p.json", "-K1", "-K2"]);
    assert!(argumente(u, Some("p".into()), &["-K1".into()], false).is_err());
    assert!(argumente(u, None, &["a".into(), "b".into()], false).is_err());
    let i = finden("info").unwrap();
    assert_eq!(
        argumente(i, Some("p".into()), &[], true).unwrap(),
        ["info", "p", "--json"]
    );
    let k = finden("kennbuchstaben").unwrap();
    assert_eq!(argumente(k, None, &[], false).unwrap(), ["kennbuchstaben"]);
    let kl = finden("kabel-loeschen").unwrap();
    assert!(argumente(kl, Some("p".into()), &["--json".into()], false).is_err());
}
