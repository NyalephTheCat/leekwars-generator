//! The C functions, called from Rust, return exactly what `leekwars-scenario` returns.

// Calling the C ABI is unsafe by nature; each call states why its arguments are valid.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::ptr;

use leekwars_capi::{
    LwCatalog, LwStatus, lw_catalog_free, lw_catalog_from_json, lw_last_error, lw_replay_check,
    lw_run_fight, lw_string_free,
};
use leekwars_scenario::{RunOptions, catalog_from_json, replay_check_json, run_json, to_json};

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

/// Takes a string returned by the library.
fn take(s: *mut c_char) -> String {
    assert!(!s.is_null());
    // SAFETY: a non-null string returned by the library, freed once right after.
    let text = unsafe { CStr::from_ptr(s) }.to_str().unwrap().to_owned();
    // SAFETY: as above.
    unsafe { lw_string_free(s) };
    text
}

fn last_error() -> String {
    // SAFETY: the library returns a valid C string.
    unsafe { CStr::from_ptr(lw_last_error()) }
        .to_string_lossy()
        .into_owned()
}

#[test]
fn same_results_as_the_rust_api() {
    let game_data = read("../leekwars-replay/tests/fixtures/game-data.json");
    let scenario = read("../leekwars-scenario/tests/fixtures/duel.json");
    let catalog = catalog_from_json(game_data.as_bytes()).unwrap();
    let expected = to_json(&run_json(&scenario, &catalog, &RunOptions::default()).unwrap());

    let c_data = CString::new(game_data).unwrap();
    let c_scenario = CString::new(scenario).unwrap();
    let mut handle: *mut LwCatalog = ptr::null_mut();
    // SAFETY: valid C string and output pointer.
    let status = unsafe { lw_catalog_from_json(c_data.as_ptr(), &mut handle) };
    assert_eq!(status, LwStatus::Ok);

    let mut out: *mut c_char = ptr::null_mut();
    // SAFETY: live catalog, valid C strings (options null), valid output pointer.
    let status = unsafe { lw_run_fight(handle, c_scenario.as_ptr(), ptr::null(), &mut out) };
    assert_eq!(status, LwStatus::Ok, "{}", last_error());
    let result = take(out);
    assert_eq!(result, expected);

    let value: serde_json::Value = serde_json::from_str(&result).unwrap();
    let record = value["record"].to_string();
    let c_record = CString::new(record.clone()).unwrap();
    // SAFETY: as above.
    let status = unsafe { lw_replay_check(handle, c_record.as_ptr(), &mut out) };
    assert_eq!(status, LwStatus::Ok);
    assert_eq!(
        take(out),
        to_json(&replay_check_json(&record, &catalog).unwrap())
    );

    // Errors: a status, no output, a message.
    let bad = CString::new("{\"teams\": 3}").unwrap();
    out = ptr::null_mut();
    // SAFETY: as above.
    let status = unsafe { lw_run_fight(handle, bad.as_ptr(), ptr::null(), &mut out) };
    assert_eq!(status, LwStatus::BadRequest);
    assert!(out.is_null());
    assert!(last_error().contains("scenario"), "{}", last_error());
    // SAFETY: null pointers are reported, not dereferenced.
    let status = unsafe { lw_run_fight(ptr::null(), bad.as_ptr(), ptr::null(), &mut out) };
    assert_eq!(status, LwStatus::NullArgument);
    // SAFETY: as above.
    let status = unsafe { lw_run_fight(handle, bad.as_ptr(), ptr::null(), ptr::null_mut()) };
    assert_eq!(
        status,
        LwStatus::BadRequest,
        "the scenario is checked first"
    );

    // SAFETY: the handle is live and freed once.
    unsafe { lw_catalog_free(handle) };
}
