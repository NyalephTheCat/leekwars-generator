//! AIs compiled ahead of time into native plugins (`leekscript-aot`).
//!
//! A plugin holds the AI's lowered program and its compiled code; loading it costs no
//! compilation. Plugins are native code: they exist on native targets only, and a plugin
//! must have been built by the same toolchain, for this host, against the fight manifest
//! ([`crate::manifest`]) — anything else is refused when it is loaded.

use std::hash::Hasher;
use std::path::{Path, PathBuf};

use leekscript_vm::{Ai, AiOptions};

use crate::compile::AiSource;

/// The compiled plugins to run AIs from, by AI source.
#[derive(Clone, Debug, Default)]
pub struct AiPlugins {
    entries: Vec<(AiSource, PathBuf)>,
}

impl AiPlugins {
    /// No plugins.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `source` from the plugin at `path` (built by [`compile_plugin`]).
    pub fn insert(&mut self, source: AiSource, path: PathBuf) {
        match self.entries.iter_mut().find(|(s, _)| *s == source) {
            Some(e) => e.1 = path,
            None => self.entries.push((source, path)),
        }
    }

    /// The plugin of an AI source.
    pub fn get(&self, source: &AiSource) -> Option<&Path> {
        self.entries
            .iter()
            .find(|(s, _)| s == source)
            .map(|(_, p)| p.as_path())
    }

    /// Number of plugins.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A file name for the plugin of `source` (a hash of its files, entry, version and strict
/// flag, with the host's library extension): distinct AIs get distinct files.
pub fn plugin_file_name(source: &AiSource) -> String {
    // FNV-1a 64: stable across builds and platforms.
    struct Fnv(u64);
    impl Hasher for Fnv {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    for (path, text) in &source.files {
        for part in [path.as_bytes(), &[0], text.as_bytes(), &[0]] {
            h.write(part);
        }
    }
    h.write(source.entry.as_bytes());
    h.write(&[0, source.version, u8::from(source.strict)]);
    format!("ai-{:016x}.{}", h.finish(), std::env::consts::DLL_EXTENSION)
}

/// Compiles an AI (includes resolved among its files) into the plugin `out`. Fails when the
/// AI does not compile (with the farmer-log message of its error) or cannot be built.
#[cfg(not(target_arch = "wasm32"))]
pub fn compile_plugin(source: &AiSource, out: &Path) -> Result<(), String> {
    let c = crate::compile::compile(source);
    let Some(program) = leekscript_aot::PluginProgram::from_compiled(&source.entry, &c.compiled)
    else {
        return Err(c.error.unwrap_or_else(|| "Invalid AI".to_owned()));
    };
    leekscript_aot::build(&[program], out, &leekscript_aot::BuildOptions::default())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use leekscript_aot::Plugin;

    /// Per-thread cache of the plugins loaded, by path.
    type Cache = Vec<(PathBuf, Rc<Plugin>)>;

    thread_local! {
        static PLUGINS: std::cell::RefCell<Cache> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// The plugin at `path`, loaded once per thread.
    pub(super) fn load(path: &Path) -> Result<Rc<Plugin>, String> {
        PLUGINS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if let Some((_, p)) = cache.iter().find(|(p, _)| p == path) {
                return Ok(p.clone());
            }
            let plugin = Plugin::open(path, Some(crate::compile::manifest().hash()))
                .map_err(|e| format!("plugin {}: {e}", path.display()))?;
            if plugin.programs().len() != 1 {
                return Err(format!(
                    "plugin {}: {} programs, expected one",
                    path.display(),
                    plugin.programs().len()
                ));
            }
            let plugin = Rc::new(plugin);
            if cache.len() >= 32 {
                cache.remove(0);
            }
            cache.push((path.to_path_buf(), plugin.clone()));
            Ok(plugin)
        })
    }
}

/// The AI instance of `source` from its plugin in `plugins`: `None` when it has none (or on
/// wasm32), else the instance or the reason the plugin cannot be used.
pub(crate) fn instance(
    plugins: Option<&AiPlugins>,
    source: &AiSource,
    options: &AiOptions,
) -> Option<Result<Ai, String>> {
    let path = plugins?.get(source)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        Some(native::load(path).and_then(|plugin| {
            let program = plugin.program().ok_or("empty plugin")?;
            Ok(program.ai(options))
        }))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, options);
        None
    }
}
