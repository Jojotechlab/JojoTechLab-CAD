//! Sicher schreiben: erst in eine Hilfsdatei, dann umbenennen.
//! Bei Absturz oder voller Platte bleibt die alte Datei heil.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Datei ganz oder gar nicht ersetzen.
pub fn sicher_schreiben(pfad: impl AsRef<Path>, inhalt: impl AsRef<[u8]>) -> io::Result<()> {
    let inhalt = inhalt.as_ref();
    // Verknüpfung (Symlink): die echte Datei ersetzen, nicht die Verknüpfung
    let ziel = fs::canonicalize(pfad.as_ref()).unwrap_or_else(|_| pfad.as_ref().to_path_buf());
    let Some(name) = ziel.file_name() else {
        return fs::write(&ziel, inhalt);
    };
    let rechte = match fs::metadata(&ziel) {
        // Schreibgeschützt: nicht über den Umweg doch ersetzen
        Ok(m) if m.permissions().readonly() => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Datei ist schreibgeschützt",
            ));
        }
        Ok(m) => Some(m.permissions()),
        Err(_) => None,
    };
    let mut hilfs_name = std::ffi::OsString::from(".");
    hilfs_name.push(name);
    hilfs_name.push(format!(".{}.tmp", std::process::id()));
    let hilfs = ziel.with_file_name(hilfs_name);
    let Ok(mut datei) = fs::File::create(&hilfs) else {
        // Im Ordner darf nichts Neues angelegt werden: direkt schreiben
        return fs::write(&ziel, inhalt);
    };
    let ergebnis = (|| {
        datei.write_all(inhalt)?;
        if let Some(r) = rechte {
            datei.set_permissions(r)?;
        }
        datei.sync_all()?;
        drop(datei);
        fs::rename(&hilfs, &ziel)
    })();
    if ergebnis.is_err() {
        let _ = fs::remove_file(&hilfs);
    }
    ergebnis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ersetzt_und_raeumt_auf() {
        let o = std::env::temp_dir().join(format!("ecad-schreiben-{}", std::process::id()));
        let _ = fs::remove_dir_all(&o);
        fs::create_dir_all(&o).unwrap();
        let p = o.join("a.json");
        sicher_schreiben(&p, "eins").unwrap();
        sicher_schreiben(&p, "zwei").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "zwei");
        assert_eq!(fs::read_dir(&o).unwrap().count(), 1, "keine Hilfsdatei");
        // Ordner fehlt: klarer Fehler
        assert!(sicher_schreiben(o.join("gibtsnicht/a.json"), "x").is_err());
        #[cfg(unix)]
        {
            let l = o.join("link.json");
            std::os::unix::fs::symlink(&p, &l).unwrap();
            sicher_schreiben(&l, "drei").unwrap();
            assert_eq!(fs::read_to_string(&p).unwrap(), "drei");
            assert!(fs::symlink_metadata(&l).unwrap().is_symlink());
        }
        fs::remove_dir_all(&o).unwrap();
    }
}
