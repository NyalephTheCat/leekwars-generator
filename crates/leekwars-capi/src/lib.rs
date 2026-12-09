//! C ABI of the Leek Wars fight generator (unofficial): scenario fights with LeekScript AIs
//! and replay checks, UTF-8 JSON text in and out. Header: `include/leekwars.h` (cbindgen).
//!
//! A thin layer over [`leekwars_scenario`], so results are exactly the Rust API's:
//!
//! - game data is loaded once into an opaque [`LwCatalog`] ([`lw_catalog_from_json`],
//!   [`lw_catalog_from_snapshot`]), freed with [`lw_catalog_free`]; it is immutable and may be
//!   shared between threads;
//! - [`lw_run_fight`] and [`lw_replay_check`] write a JSON string the caller frees with
//!   [`lw_string_free`];
//! - every function returns an [`LwStatus`]; on failure [`lw_last_error`] describes it (per
//!   thread, until the next call on that thread). Panics are caught and reported as
//!   [`LwStatus::Panic`].
//!
//! ```c
//! LwCatalog *catalog;
//! char *result;
//! if (lw_catalog_from_json(game_data, &catalog) != LW_STATUS_OK) { puts(lw_last_error()); }
//! if (lw_run_fight(catalog, scenario, NULL, &result) == LW_STATUS_OK) { puts(result); lw_string_free(result); }
//! lw_catalog_free(catalog);
//! ```
//!
//! `unsafe` is denied crate-wide and allowed item by item where C forces it: exported symbols
//! (`#[unsafe(no_mangle)]`) and pointers received from C.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use leekwars_engine::catalog::Catalog;
use leekwars_scenario::{Error, RunOptions, to_json};

/// What a call did.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LwStatus {
    /// Success.
    Ok = 0,
    /// A required pointer was null.
    NullArgument = 1,
    /// A string was not valid UTF-8.
    InvalidUtf8 = 2,
    /// The input is not a valid scenario, record, options or game data.
    BadRequest = 3,
    /// The operation failed (e.g. a snapshot could not be read).
    Failed = 4,
    /// An internal error (a Rust panic, caught).
    Panic = 5,
}

/// Game data: the engine's catalog of weapons, chips and summons (opaque).
pub struct LwCatalog {
    catalog: Catalog,
}

type Failure = (LwStatus, String);

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

fn set_last_error(message: &str) {
    let text = CString::new(message.replace('\0', " ")).unwrap_or_default();
    LAST_ERROR.with_borrow_mut(|e| *e = text);
}

fn failure(e: Error) -> Failure {
    match e {
        Error::BadRequest(m) => (LwStatus::BadRequest, m),
        other => (LwStatus::Failed, other.to_string()),
    }
}

/// Runs `f`, catching panics, and records its error as the thread's last error.
fn guard(f: impl FnOnce() -> Result<(), Failure>) -> LwStatus {
    set_last_error("");
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => LwStatus::Ok,
        Ok(Err((status, message))) => {
            set_last_error(&message);
            status
        }
        Err(panic) => {
            let message = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown".to_owned());
            set_last_error(&format!("internal error: {message}"));
            LwStatus::Panic
        }
    }
}

/// Reads a C string argument.
///
/// # Safety
///
/// `p` is null or points to a NUL-terminated string valid for `'a`.
#[allow(unsafe_code)]
unsafe fn read_str<'a>(p: *const c_char, what: &str) -> Result<&'a str, Failure> {
    if p.is_null() {
        return Err((LwStatus::NullArgument, format!("`{what}` is null")));
    }
    // SAFETY: `p` is not null and, per this function's contract, a valid C string.
    let text = unsafe { CStr::from_ptr(p) };
    text.to_str()
        .map_err(|e| (LwStatus::InvalidUtf8, format!("`{what}`: {e}")))
}

/// Writes an output argument.
///
/// # Safety
///
/// `out` is null or valid for writes of a `T`.
#[allow(unsafe_code)]
unsafe fn write_out<T>(out: *mut T, value: T) -> Result<(), Failure> {
    if out.is_null() {
        return Err((LwStatus::NullArgument, "output pointer is null".into()));
    }
    // SAFETY: `out` is not null and, per this function's contract, valid for writes.
    unsafe { out.write(value) };
    Ok(())
}

/// Borrows a catalog handle.
///
/// # Safety
///
/// `p` is null or a live pointer returned by `lw_catalog_from_*`.
#[allow(unsafe_code)]
unsafe fn catalog_ref<'a>(p: *const LwCatalog) -> Result<&'a Catalog, Failure> {
    // SAFETY: per this function's contract, `p` is null or points to a live `LwCatalog`.
    unsafe { p.as_ref() }
        .map(|c| &c.catalog)
        .ok_or_else(|| (LwStatus::NullArgument, "`catalog` is null".into()))
}

/// Hands a JSON string to C.
///
/// # Safety
///
/// As [`write_out`].
#[allow(unsafe_code)]
unsafe fn write_json(out: *mut *mut c_char, json: String) -> Result<(), Failure> {
    let text = CString::new(json).map_err(|e| (LwStatus::Panic, e.to_string()))?;
    let raw = text.into_raw();
    // SAFETY: forwarded contract.
    unsafe { write_out(out, raw) }.inspect_err(|_| {
        // SAFETY: `raw` comes from `CString::into_raw` just above and was not handed out.
        drop(unsafe { CString::from_raw(raw) });
    })
}

/// Loads game data in the site's `data/get-all` format (JSON text) into `*out`.
///
/// # Safety
///
/// `game_data` is a NUL-terminated string; `out` is valid for writes. Free the handle with
/// [`lw_catalog_free`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lw_catalog_from_json(
    game_data: *const c_char,
    out: *mut *mut LwCatalog,
) -> LwStatus {
    guard(|| {
        // SAFETY: forwarded contract.
        let text = unsafe { read_str(game_data, "game_data") }?;
        let catalog = leekwars_scenario::catalog_from_json(text.as_bytes()).map_err(failure)?;
        let handle = Box::into_raw(Box::new(LwCatalog { catalog }));
        // SAFETY: forwarded contract.
        unsafe { write_out(out, handle) }.inspect_err(|_| {
            // SAFETY: `handle` comes from `Box::into_raw` just above and was not handed out.
            drop(unsafe { Box::from_raw(handle) });
        })
    })
}

/// Loads the game data of a snapshot directory (holding `snapshot.toml`), or of the latest
/// snapshot of a directory of snapshots, into `*out`.
///
/// # Safety
///
/// `path` is a NUL-terminated UTF-8 path; `out` is valid for writes. Free the handle with
/// [`lw_catalog_free`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lw_catalog_from_snapshot(
    path: *const c_char,
    out: *mut *mut LwCatalog,
) -> LwStatus {
    guard(|| {
        // SAFETY: forwarded contract.
        let path = unsafe { read_str(path, "path") }?;
        let catalog = leekwars_scenario::catalog_from_snapshot(Path::new(path)).map_err(failure)?;
        let handle = Box::into_raw(Box::new(LwCatalog { catalog }));
        // SAFETY: forwarded contract.
        unsafe { write_out(out, handle) }.inspect_err(|_| {
            // SAFETY: `handle` comes from `Box::into_raw` just above and was not handed out.
            drop(unsafe { Box::from_raw(handle) });
        })
    })
}

/// Frees a catalog (null is ignored).
///
/// # Safety
///
/// `catalog` is null or a pointer returned by `lw_catalog_from_*`, not freed yet and not in
/// use by another thread.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lw_catalog_free(catalog: *mut LwCatalog) {
    if !catalog.is_null() {
        // SAFETY: per the contract, it comes from `Box::into_raw` and is freed only once.
        drop(unsafe { Box::from_raw(catalog) });
    }
}

/// Plays a scenario (JSON text, the generator's scenario format) and writes the result JSON
/// (`record`, `winner`, `duration`, `fight_ids`, `ai_logs`, `turn_ops`, `registers`) to
/// `*out_json`. `options_json` may be null, or `{"jit": true}` to run the AIs compiled.
///
/// # Safety
///
/// `catalog` is a live catalog; the strings are NUL-terminated (`options_json` may be null);
/// `out_json` is valid for writes. Free the result with [`lw_string_free`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lw_run_fight(
    catalog: *const LwCatalog,
    scenario_json: *const c_char,
    options_json: *const c_char,
    out_json: *mut *mut c_char,
) -> LwStatus {
    guard(|| {
        // SAFETY: forwarded contract.
        let catalog = unsafe { catalog_ref(catalog) }?;
        // SAFETY: forwarded contract.
        let scenario = unsafe { read_str(scenario_json, "scenario_json") }?;
        let options = if options_json.is_null() {
            RunOptions::default()
        } else {
            // SAFETY: forwarded contract (not null).
            let text = unsafe { read_str(options_json, "options_json") }?;
            leekwars_scenario::run_options_from_json(text).map_err(failure)?
        };
        let result = leekwars_scenario::run_json(scenario, catalog, &options).map_err(failure)?;
        // SAFETY: forwarded contract.
        unsafe { write_json(out_json, to_json(&result)) }
    })
}

/// Replays a fight record (JSON text, `fight/get` format) through the engine and writes
/// `{"ok", "actions", "divergence"}` to `*out_json`.
///
/// # Safety
///
/// `catalog` is a live catalog; `record_json` is NUL-terminated; `out_json` is valid for
/// writes. Free the result with [`lw_string_free`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lw_replay_check(
    catalog: *const LwCatalog,
    record_json: *const c_char,
    out_json: *mut *mut c_char,
) -> LwStatus {
    guard(|| {
        // SAFETY: forwarded contract.
        let catalog = unsafe { catalog_ref(catalog) }?;
        // SAFETY: forwarded contract.
        let record = unsafe { read_str(record_json, "record_json") }?;
        let result = leekwars_scenario::replay_check_json(record, catalog).map_err(failure)?;
        // SAFETY: forwarded contract.
        unsafe { write_json(out_json, to_json(&result)) }
    })
}

/// Frees a string returned by this library (null is ignored).
///
/// # Safety
///
/// `s` is null or a string returned by this library, not freed yet.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lw_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: per the contract, it comes from `CString::into_raw` and is freed only once.
        drop(unsafe { CString::from_raw(s) });
    }
}

/// The message of the last failed call on this thread ("" if it succeeded). Valid until the
/// next call into this library on the same thread; do not free it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn lw_last_error() -> *const c_char {
    LAST_ERROR.with_borrow(|e| e.as_ptr())
}

/// The library's version (static string; do not free it).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn lw_version() -> *const c_char {
    VERSION.as_ptr()
}

const VERSION: &CStr =
    match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
        Ok(v) => v,
        Err(_) => panic!("version with a NUL byte"),
    };
