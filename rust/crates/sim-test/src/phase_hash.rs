//! M1a per-phase state hash recorder (harness side; measurement only).
//!
//! After every system that runs in a sampled tick, [`Recorder`] hashes the whole
//! state canonically: every live entity in ascending id order with each registered
//! component in its save encoding, the archetype layout (which fixes query order),
//! the system's own save state and every resource part a save writes (hash maps in
//! sorted key order, never raw struct bytes or padding). Lines written:
//! - `T <tick> <hash>`: the digest of every phase of a sampled tick;
//! - `P <tick> <index> <system> <phase> <part>=<hash> …` per phase when `detail`;
//! - a RON dump of the state after phase `dump` = (tick, index) into `<out>.dump/`.
//!
//! [`install_from_env`] enables it in any engine built by `colony_engine` when
//! `WORLDSIM_PHASE_HASH_OUT` is set (`_EVERY`, `_FROM`, `_TO`, `_DETAIL=1`,
//! `_DUMP=tick:index`), so test binaries can be compared by
//! `tools/v8/first_divergence.sh`. The simulation never reads the recorder.
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use hecs::World;
use serde::Serialize;
use sim_core::rng::mix;
use sim_engine::{PhaseObserver, RuntimeSystem, SimEngine, SimResources};
use sim_systems::save::{self, PartVisitor};

/// A streaming 64-bit hash over 8-byte words with the splitmix64 finalizer.
/// Same input bytes give the same value on every build and platform.
#[derive(Debug, Clone)]
pub struct StateHasher {
    state: u64,
    pending: u64,
    filled: u32,
    bytes: u64,
}

impl StateHasher {
    /// A hasher whose state starts at `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            state: mix(seed),
            pending: 0,
            filled: 0,
            bytes: 0,
        }
    }

    /// Fold one whole word.
    pub fn word(&mut self, word: u64) {
        self.state = mix(self.state ^ word);
    }

    /// The digest of everything written so far (the hasher stays usable).
    pub fn finish(&self) -> u64 {
        let tail = self.pending ^ (u64::from(self.filled) << 56);
        mix(mix(self.state ^ tail) ^ self.bytes)
    }
}

impl Write for StateHasher {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for &byte in buf {
            self.pending |= u64::from(byte) << (8 * self.filled);
            self.filled += 1;
            if self.filled == 8 {
                let word = self.pending;
                self.word(word);
                self.pending = 0;
                self.filled = 0;
            }
        }
        self.bytes = self.bytes.wrapping_add(buf.len() as u64);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The hash of one value in its save encoding.
fn hash_value<T: Serialize + ?Sized>(value: &T) -> Result<u64, String> {
    let mut hasher = StateHasher::new(0);
    save::encode_into(&mut hasher, value)?;
    Ok(hasher.finish())
}

struct PartHashes(Vec<(&'static str, u64)>);

impl PartVisitor for PartHashes {
    fn part<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Result<(), String> {
        self.0.push((name, hash_value(value)?));
        Ok(())
    }
}

struct PartRon(Vec<(&'static str, String)>);

impl PartVisitor for PartRon {
    fn part<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Result<(), String> {
        let config = ron::ser::PrettyConfig::new().depth_limit(64);
        let text = ron::ser::to_string_pretty(value, config).map_err(|e| e.to_string())?;
        self.0.push((name, text));
        Ok(())
    }
}

/// Every named part hash of the state after one phase: `entities`, `layout`,
/// `system` (the system's own save state) and each resource part.
pub fn phase_parts(
    world: &World,
    resources: &SimResources,
    system: Option<&dyn RuntimeSystem>,
) -> Result<Vec<(&'static str, u64)>, String> {
    let mut parts = PartHashes(Vec::new());
    let mut hasher = StateHasher::new(1);
    save::world::write_entities(world, &mut hasher)?;
    parts.0.push(("entities", hasher.finish()));
    let mut hasher = StateHasher::new(2);
    save::world::write_layout(world, &mut hasher)?;
    parts.0.push(("layout", hasher.finish()));
    if let Some(system) = system {
        let state = system.save_state()?;
        let mut hasher = StateHasher::new(3);
        hasher.write_all(&state).map_err(|e| e.to_string())?;
        parts.0.push(("system", hasher.finish()));
    }
    save::visit_resource_parts(world, resources, &mut parts)?;
    Ok(parts.0)
}

/// One digest of a list of part hashes.
pub fn combine(parts: &[(&'static str, u64)]) -> u64 {
    let mut hasher = StateHasher::new(4);
    for (_, hash) in parts {
        hasher.word(*hash);
    }
    hasher.finish()
}

/// The whole-state digest of an engine at a tick boundary (no system state).
pub fn state_digest(engine: &SimEngine) -> Result<u64, String> {
    Ok(combine(&phase_parts(
        &engine.world,
        &engine.resources,
        None,
    )?))
}

/// What a [`Recorder`] samples and writes.
#[derive(Debug, Clone)]
pub struct Config {
    /// Output file (the dump goes to `<out>.dump/`).
    pub out: PathBuf,
    /// Hash ticks `from, from + every, …` up to `to` inclusive.
    pub every: u64,
    /// First hashed tick.
    pub from: u64,
    /// Last hashed tick.
    pub to: u64,
    /// Also write one `P` line per phase.
    pub detail: bool,
    /// Dump the state after phase (tick, system index).
    pub dump: Option<(u64, usize)>,
}

impl Config {
    /// A config from `WORLDSIM_PHASE_HASH_*`; `None` when `_OUT` is unset.
    pub fn from_env() -> Option<Self> {
        let out = std::env::var_os("WORLDSIM_PHASE_HASH_OUT")?;
        let num = |key: &str, default: u64| {
            std::env::var(key)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        let dump = std::env::var("WORLDSIM_PHASE_HASH_DUMP")
            .ok()
            .and_then(|v| {
                let (tick, index) = v.split_once(':')?;
                Some((tick.parse().ok()?, index.parse().ok()?))
            });
        Some(Self {
            out: PathBuf::from(out),
            every: num("WORLDSIM_PHASE_HASH_EVERY", 1).max(1),
            from: num("WORLDSIM_PHASE_HASH_FROM", 0),
            to: num("WORLDSIM_PHASE_HASH_TO", u64::MAX),
            detail: std::env::var("WORLDSIM_PHASE_HASH_DETAIL").is_ok_and(|v| v == "1"),
            dump,
        })
    }
}

/// The per-phase observer that writes the hash lines.
pub struct Recorder {
    config: Config,
    out: BufWriter<File>,
    tick: Option<u64>,
    tick_hash: StateHasher,
}

impl Recorder {
    /// A recorder writing to `config.out` (created or truncated).
    pub fn new(config: Config) -> std::io::Result<Self> {
        let out = BufWriter::new(File::create(&config.out)?);
        Ok(Self {
            config,
            out,
            tick: None,
            tick_hash: StateHasher::new(5),
        })
    }

    fn close_tick(&mut self) {
        if let Some(tick) = self.tick.take() {
            let _ = writeln!(self.out, "T {tick} {:016x}", self.tick_hash.finish());
            self.tick_hash = StateHasher::new(5);
        }
    }

    fn sampled(&self, tick: u64) -> bool {
        tick >= self.config.from
            && tick <= self.config.to
            && (tick - self.config.from).is_multiple_of(self.config.every)
    }

    fn dump(&self, world: &World, resources: &SimResources) -> Result<(), String> {
        let mut dir = self.config.out.clone().into_os_string();
        dir.push(".dump");
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let entities = save::world::dump_entities(world).join("\n");
        std::fs::write(dir.join("entities.txt"), entities).map_err(|e| e.to_string())?;
        let mut parts = PartRon(Vec::new());
        save::visit_resource_parts(world, resources, &mut parts)?;
        for (name, text) in parts.0 {
            std::fs::write(dir.join(format!("{name}.ron")), text).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl PhaseObserver for Recorder {
    fn after_system(
        &mut self,
        tick: u64,
        index: usize,
        system: &dyn RuntimeSystem,
        world: &World,
        resources: &SimResources,
    ) {
        if self.config.dump == Some((tick, index)) {
            if let Err(error) = self.dump(world, resources) {
                let _ = writeln!(self.out, "E dump {error}");
            }
        }
        if !self.sampled(tick) {
            return;
        }
        if self.tick != Some(tick) {
            self.close_tick();
            self.tick = Some(tick);
        }
        match phase_parts(world, resources, Some(system)) {
            Ok(parts) => {
                let phase = combine(&parts);
                self.tick_hash.word(phase);
                if self.config.detail {
                    let _ = write!(self.out, "P {tick} {index} {} {phase:016x}", system.name());
                    for (name, hash) in &parts {
                        let _ = write!(self.out, " {name}={hash:016x}");
                    }
                    let _ = writeln!(self.out);
                }
            }
            Err(error) => {
                let _ = writeln!(self.out, "E {tick} {index} {} {error}", system.name());
            }
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.close_tick();
        let _ = self.out.flush();
    }
}

static INSTANCES: AtomicU32 = AtomicU32::new(0);

/// Install a [`Recorder`] from `WORLDSIM_PHASE_HASH_*` (no-op when unset). The
/// n-th engine of a process (n > 0) writes to `<out>.<n>`.
pub fn install_from_env(engine: &mut SimEngine) {
    let Some(mut config) = Config::from_env() else {
        return;
    };
    let n = INSTANCES.fetch_add(1, Ordering::Relaxed);
    if n > 0 {
        let mut path = config.out.into_os_string();
        path.push(format!(".{n}"));
        config.out = PathBuf::from(path);
    }
    match Recorder::new(config) {
        Ok(recorder) => engine.set_phase_observer(Some(Box::new(recorder))),
        Err(error) => eprintln!("WORLDSIM_PHASE_HASH_OUT: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hasher_is_split_independent_and_order_sensitive() {
        let mut a = StateHasher::new(0);
        a.write_all(b"abcdefghijk").unwrap();
        let mut b = StateHasher::new(0);
        b.write_all(b"abc").unwrap();
        b.write_all(b"defghijk").unwrap();
        assert_eq!(a.finish(), b.finish());
        let mut c = StateHasher::new(0);
        c.write_all(b"abcdefghikj").unwrap();
        assert_ne!(a.finish(), c.finish());
        let mut d = StateHasher::new(0);
        d.write_all(b"abcdefghijk\0").unwrap();
        assert_ne!(a.finish(), d.finish(), "length is part of the hash");
    }

    #[test]
    fn recorder_leaves_the_trajectory_unchanged() {
        let mut plain = crate::scenes::colony_scene(1);
        let mut observed = crate::scenes::colony_scene(1);
        let dir = std::env::temp_dir().join(format!("phase_hash_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = Config {
            out: dir.join("hash.txt"),
            every: 7,
            from: 0,
            to: u64::MAX,
            detail: true,
            dump: Some((14, 0)),
        };
        observed.set_phase_observer(Some(Box::new(Recorder::new(config).unwrap())));
        for _ in 0..200 {
            plain.tick();
            observed.tick();
        }
        drop(observed.take_phase_observer());
        assert_eq!(
            state_digest(&plain).unwrap(),
            state_digest(&observed).unwrap()
        );
        let text = std::fs::read_to_string(dir.join("hash.txt")).unwrap();
        assert!(
            text.lines().any(|l| l.starts_with("T 196 ")),
            "sampled ticks written"
        );
        assert!(
            text.lines().any(|l| l.starts_with("P 0 0 ")),
            "detail lines written"
        );
        assert!(
            !text.lines().any(|l| l.starts_with('E')),
            "no hash errors: {text}"
        );
        assert!(dir.join("hash.txt.dump/entities.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
