//! Farmer logs in the reference's JSON shape: `[action index, type, …]` per entry, grouped by
//! the fid of the AI object that wrote them, with the per-farmer size budget (AIs spec §10).

use std::collections::BTreeMap;

use leekscript_runtime::{LogEntry, LogLevel};
use serde_json::{Value as Json, json};

/// One farmer-log entry: `[action index, type, …]` (the reference's line without its fid).
pub type LogLine = Json;

/// Entry types of the reference's farmer log.
pub mod kinds {
    /// `debug`.
    pub const STANDARD: i64 = 1;
    /// `debugW`.
    pub const WARNING: i64 = 2;
    /// `debugE`.
    pub const ERROR: i64 = 3;
    /// `mark`.
    pub const MARK: i64 = 4;
    /// `pause`.
    pub const PAUSE: i64 = 5;
    /// System entry, standard.
    pub const SSTANDARD: i64 = 6;
    /// System entry, warning.
    pub const SWARNING: i64 = 7;
    /// System entry, error.
    pub const SERROR: i64 = 8;
    /// `markText`.
    pub const MARK_TEXT: i64 = 9;
    /// `clearMarks`.
    pub const CLEAR_MARKS: i64 = 10;
    /// The budget is exhausted.
    pub const TOO_MUCH_DEBUG: i64 = 11;
}

/// Size budget of a farmer log.
pub const MAX_SIZE: usize = 500_000;
/// System entries still kept after the budget is exhausted.
pub const SYSTEM_AFTER_LIMIT: u32 = 10;

/// One farmer's budget.
#[derive(Clone, Copy, Debug, Default)]
struct Budget {
    size: usize,
    exhausted: bool,
    system_after: u32,
}

/// The farmer logs of a fight.
#[derive(Clone, Debug, Default)]
pub struct FarmerLogs {
    /// Entries by writer fid.
    pub by_entity: BTreeMap<i32, Vec<LogLine>>,
    /// The farmer (AI owner) of each starting fid.
    pub farmers: Vec<i64>,
    budgets: BTreeMap<i64, Budget>,
}

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

impl FarmerLogs {
    fn push(&mut self, fid: i32, line: LogLine) {
        self.by_entity.entry(fid).or_default().push(line);
    }

    fn budget(&mut self, fid: i32) -> &mut Budget {
        let farmer = usize::try_from(fid)
            .ok()
            .and_then(|i| self.farmers.get(i))
            .copied()
            .unwrap_or(i64::from(fid));
        self.budgets.entry(farmer).or_default()
    }

    /// The reference's `addSize`: false when the entry does not fit (the first overflow writes
    /// a `TOO_MUCH_DEBUG` entry).
    fn add_size(&mut self, fid: i32, at: usize, size: usize) -> bool {
        let b = self.budget(fid);
        if b.size + size > MAX_SIZE {
            if !b.exhausted {
                b.exhausted = true;
                b.size = MAX_SIZE;
                self.push(0, json!([at, kinds::TOO_MUCH_DEBUG]));
            }
            return false;
        }
        b.size += size;
        true
    }

    fn bypass(&mut self, fid: i32) -> bool {
        let b = self.budget(fid);
        if b.system_after >= SYSTEM_AFTER_LIMIT {
            return false;
        }
        b.system_after += 1;
        true
    }

    /// A console line (`debug*`).
    #[allow(clippy::too_many_arguments)]
    pub fn console(
        &mut self,
        fid: i32,
        at: usize,
        kind: i64,
        text: String,
        color: i64,
        file: &str,
        line: i64,
    ) {
        let mut text = text;
        let b = *self.budget(fid);
        let len = units(&text);
        if !b.exhausted && b.size != MAX_SIZE && b.size + 20 + len > MAX_SIZE {
            let keep = MAX_SIZE.saturating_sub(b.size + 20 + 6);
            let cut: Vec<u16> = text.encode_utf16().take(keep).collect();
            text = format!("{} [...]", String::from_utf16_lossy(&cut));
        }
        if !self.add_size(fid, at, 20 + units(&text)) {
            return;
        }
        self.push(fid, json!([at, kind, text, color, file, line]));
    }

    /// A system entry written while an AI runs (parameters cut to `[...]` beyond the budget).
    pub fn system(
        &mut self,
        fid: i32,
        at: usize,
        kind: i64,
        trace: &str,
        code: i64,
        params: Option<Vec<Json>>,
    ) {
        let mut after = false;
        if !self.add_size(fid, at, 20) {
            if !self.bypass(fid) {
                return;
            }
            after = true;
        }
        let mut line = vec![json!(at), json!(kind), json!(trace), json!(code)];
        if let Some(p) = params {
            let mut out = Vec::with_capacity(p.len());
            for v in p {
                let len = v.as_str().map_or(4, units);
                if after || self.add_size(fid, at, len) {
                    out.push(v);
                } else {
                    out.push(json!("[...]"));
                }
            }
            line.push(Json::Array(out));
        }
        self.push(fid, Json::Array(line));
    }

    /// A system entry written outside an AI run (load time, invalid AI): sized as a whole.
    pub fn system_plain(
        &mut self,
        fid: i32,
        at: usize,
        kind: i64,
        code: i64,
        params: Option<Vec<String>>,
    ) {
        let size = 20 + params.iter().flatten().map(|p| units(p)).sum::<usize>();
        if !self.add_size(fid, at, size) && !self.bypass(fid) {
            return;
        }
        let mut line = vec![json!(at), json!(kind), json!(""), json!(code)];
        if let Some(p) = params {
            line.push(Json::Array(p.into_iter().map(Json::String).collect()));
        }
        self.push(fid, Json::Array(line));
    }

    /// `mark` / `markText` / `clearMarks` / `pause`.
    pub fn mark(&mut self, fid: i32, at: usize, line: LogLine, size: usize) {
        if self.add_size(fid, at, size) {
            self.push(fid, line);
        }
    }

    /// A language log entry (logged errors and warnings; console lines of the library).
    pub fn language(&mut self, fid: i32, at: usize, entry: LogEntry) {
        match entry {
            LogEntry::Console { level, text, color } => {
                let kind = match level {
                    LogLevel::Standard => kinds::STANDARD,
                    LogLevel::Warning => kinds::WARNING,
                    LogLevel::Error => kinds::ERROR,
                };
                self.console(fid, at, kind, text, color.map_or(-1, i64::from), "", 0);
            }
            LogEntry::System {
                error,
                code,
                params,
                trace,
            } => {
                let kind = if error {
                    kinds::SERROR
                } else {
                    kinds::SWARNING
                };
                self.system(
                    fid,
                    at,
                    kind,
                    &trace,
                    i64::from(code.ordinal()),
                    Some(params.into_iter().map(Json::String).collect()),
                );
            }
        }
    }
}
