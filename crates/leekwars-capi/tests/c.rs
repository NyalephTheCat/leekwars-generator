//! Compiles `tests/c/smoke.c` against `include/leekwars.h` and the cdylib with the system C
//! compiler (`$CC`, else `cc`), and runs it on the golden duel of `leekwars-scenario`.
//! Skipped when no C compiler is found.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The directory holding the cdylib built for this test run.
fn library_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let deps = exe.parent().unwrap();
    let name = format!(
        "{}leekwars_capi{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    [deps, deps.parent().unwrap()]
        .into_iter()
        .find(|d| d.join(&name).is_file())
        .unwrap_or_else(|| panic!("{name} not found near {}", deps.display()))
        .to_path_buf()
}

#[test]
fn c_program_plays_the_golden_duel() {
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    if Command::new(&cc).arg("--version").output().is_err() {
        eprintln!("skipped: no C compiler `{cc}`");
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lib = library_dir();
    let exe = Path::new(env!("CARGO_TARGET_TMPDIR")).join("leekwars_capi_smoke");
    let status = Command::new(&cc)
        .arg(dir.join("tests/c/smoke.c"))
        .arg("-std=c99")
        .arg("-Wall")
        .arg("-Werror")
        .arg("-I")
        .arg(dir.join("include"))
        .arg("-L")
        .arg(&lib)
        .arg("-lleekwars_capi")
        .arg(format!("-Wl,-rpath,{}", lib.display()))
        .arg("-o")
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success(), "C compilation failed");
    let fixtures = dir.join("../leekwars-scenario/tests/fixtures");
    // Cargo's library path may list a stale uplifted copy (`target/<profile>/`) first.
    let output = Command::new(&exe)
        .env("LD_LIBRARY_PATH", &lib)
        .arg(dir.join("../leekwars-replay/tests/fixtures/game-data.json"))
        .arg(fixtures.join("duel.json"))
        .arg(fixtures.join("duel.result.json"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
