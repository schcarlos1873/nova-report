//! Instalação de extensões a partir de pasta e de `.zip` (RF-BC-EXT-02/08).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use nova_extensions::install::install;

const HOST: &str = "0.1.0";

struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("nr-inst-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn test_ext() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extensions/nova.test-binary-1.0.0")
}

fn zip_dir(src: &Path, out: &Path, prefix: &str) {
    let mut w = zip::ZipWriter::new(std::fs::File::create(out).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for e in std::fs::read_dir(src).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            w.start_file(format!("{prefix}{}", p.file_name().unwrap().to_string_lossy()), opts).unwrap();
            w.write_all(&std::fs::read(&p).unwrap()).unwrap();
        }
    }
    w.finish().unwrap();
}

#[test]
fn installs_from_folder_and_replaces_same_version() {
    let dest = Tmp::new();
    let r = install(&test_ext(), &dest.0, HOST).unwrap();
    assert!(r.installed && !r.replaced, "{r:?}");
    let target = dest.0.join("nova.test-binary-1.0.0");
    assert!(target.join("encoder.wasm").is_file());
    assert!(target.join("extension.json").is_file());
    let again = install(&test_ext(), &dest.0, HOST).unwrap();
    assert!(again.installed && again.replaced);
}

#[test]
fn installs_from_zip_with_or_without_top_folder() {
    for prefix in ["", "nova.test-binary-1.0.0/"] {
        let (dest, work) = (Tmp::new(), Tmp::new());
        let z = work.0.join("ext.zip");
        zip_dir(&test_ext(), &z, prefix);
        let r = install(&z, &dest.0, HOST).unwrap();
        assert!(r.installed, "{prefix:?}: {:?}", r.validation.extension.diagnostics);
        assert!(dest.0.join("nova.test-binary-1.0.0/encoder.wasm").is_file());
    }
}

#[test]
fn invalid_extension_is_not_copied() {
    let (dest, work) = (Tmp::new(), Tmp::new());
    let bad = work.0.join("ruim");
    std::fs::create_dir_all(&bad).unwrap();
    for e in std::fs::read_dir(test_ext()).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, bad.join(p.file_name().unwrap())).unwrap();
        }
    }
    std::fs::write(bad.join("encoder.wasm"), b"\0asm adulterado").unwrap();
    let r = install(&bad, &dest.0, HOST).unwrap();
    assert!(!r.installed);
    assert!(r.validation.extension.diagnostics.iter().any(|d| d.message.contains("não confere")));
    assert_eq!(std::fs::read_dir(&dest.0).unwrap().count(), 0, "nada foi copiado");
}

#[test]
fn zip_slip_and_wrong_files_are_refused() {
    let (dest, work) = (Tmp::new(), Tmp::new());
    let z = work.0.join("mal.zip");
    {
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        w.start_file("../../fora.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
    }
    let e = install(&z, &dest.0, HOST).unwrap_err();
    assert!(e.contains("caminho inseguro"), "{e}");
    let txt = work.0.join("leia.txt");
    std::fs::write(&txt, "x").unwrap();
    assert!(install(&txt, &dest.0, HOST).unwrap_err().contains(".zip"));
}
