//! WorldSim test harness crate (T7.5.5.D scaffold).
//!
//! Hosts long-running simulation tests and cross-crate integration scenarios.
//! Tests live under `tests/` (Cargo integration tests).
//!
//! V7 reset 0.7.0 — Phase 0 v0.1.3 patch Section 4.4.

/// M5: the allocator byte counter of `worldsim_perf` (measurement only).
pub mod alloc;
/// Feature-only decision-arm profiling, exported separately from simulation outputs.
#[cfg(feature = "perf_arms")]
pub mod arm_profile;
/// M1.5: the standing colony benchmark (`worldsim_perf bench`, ADR 0016 C3).
pub mod bench;
/// Explicit immutable content selection for headless CLI entry points.
pub mod content_boot;
/// M6a food observations and isolated data-only fixture commands.
pub mod m6a;
/// M3 pathfinding benchmark (`worldsim_perf nav-bench`).
pub mod nav_bench;
/// Revitalize Pass 15: tick timings, the stress world and snapshot costs (`worldsim_perf`).
pub mod perf;
/// PERF2-0: stress scenes and the whole-game sim baseline (`worldsim_perf perf2-scene|perf2-sim`).
pub mod perf2;
/// M1a: per-phase canonical state hash recorder (`tools/v8/first_divergence.sh`).
pub mod phase_hash;
/// Headless measurements and trajectory fingerprints.
pub mod probe;
/// Shared production-scene fixtures.
pub mod scenes;
/// Separate read-only chronicle kind and cause diagnostic export.
pub mod story_diagnostics;
/// Read-only annual story metrics over durable chronicle causes.
pub mod story_yield;

/// The live game's engine for world `seed` (`scenes::baseline_scene`): the
/// starting point of every test that runs the game's rules.
pub fn baseline_engine(seed: u64) -> sim_engine::SimEngine {
    scenes::baseline_scene(seed)
}

/// The M1 colony world's engine for world `seed` (`scenes::colony_scene`):
/// the starting point of every test that runs the colony (ADR 0014).
pub fn colony_engine(seed: u64) -> sim_engine::SimEngine {
    let mut engine = scenes::colony_scene(seed);
    phase_hash::install_from_env(&mut engine);
    engine
}
/// Pass 18: `worldsim_perf`'s `subprofile` block (feature `subprofile` only).
#[cfg(feature = "subprofile")]
pub mod subprofile_report;

#[cfg(test)]
mod tests {
    #[test]
    fn baseline_engine_is_the_baseline_scene_at_tick_zero() {
        let engine = super::baseline_engine(3);
        assert_eq!(engine.current_tick(), 0);
        assert_eq!(
            engine.resources.rules,
            sim_core::rules::WorldRules::baseline(3)
        );
        assert_eq!(
            super::probe::fingerprint(&engine),
            super::probe::fingerprint(&super::scenes::baseline_scene(3))
        );
    }
}

/// Immediate refusal for the retired live old-colony shadow runner.
pub mod mind_shadow;

/// Independent runtime mind reason coverage for colony probes.
pub mod mind_coverage;

/// Explicit post-timing synthetic mind history capacity companion.
pub mod mind_memory;
