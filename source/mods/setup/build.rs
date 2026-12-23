use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(p) = env::var("RC_EXE") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    Some(PathBuf::from("rc.exe"))
}

fn main() {
    println!("cargo:rerun-if-changed=assets/resources.rc");
    println!("cargo:rerun-if-changed=assets/vitrainer.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/vi_emblem.png");
    println!("cargo:rerun-if-changed=assets/wordmark.png");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let rc_file = manifest_dir.join("assets").join("resources.rc");
    let res_file = out_dir.join("vitrainer_setup.res");

    if let Some(rc) = find_rc_exe() {
        let status = Command::new(&rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_file)
            .arg(&rc_file)
            .current_dir(manifest_dir.join("assets"))
            .status();
        match status {
            Ok(s) if s.success() && res_file.is_file() => {
                println!("cargo:rustc-link-arg-bins={}", res_file.display());
            }
            Ok(s) => panic!("rc.exe failed with status {s}"),
            Err(e) => panic!("Failed to run rc.exe ({}): {e}", rc.display()),
        }
    }
}
