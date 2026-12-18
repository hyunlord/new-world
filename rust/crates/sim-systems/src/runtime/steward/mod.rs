//! Priority 125, interval 360: after assignment, plan ordinary orders in data order once every
//! `PASS_TICKS` (360) ticks. SIMFIX1 (D-SIMFIX1-22/24): `daylife.steward.pass_slices` > 1 runs the
//! system every tick and splits the pass's rules in data order into that many contiguous slices on the
//! period's first ticks (needs tracking and zone growth stay on the first); the shipped value is 1.
//! Reads: colony, people, registered rules.
//! Writes: ordinary command effects and steward provenance.
//! Events: StewardAction for accepted ordinary orders; no RNG draws.
mod arming;
mod chieftain;
mod completion;
pub mod defence;
pub mod food;
mod house_profile;
mod housing;
pub mod lifecycle;
mod livestock;
pub mod planning;
mod production;
mod visitors;
pub(crate) use chieftain::permits_food_gathering;
pub(crate) use visitors::food_plan;
mod zone_growth;
use hecs::World;
use sim_core::colony::{steward::rules, Command};
use sim_engine::{RuntimeSystem, SimResources};

/// Ticks between two planning passes (each rule's own cooldown counts from its slice tick).
pub const PASS_TICKS: u64 = 360;

/// Deterministic optional colony assistant; default state is disabled.
#[derive(Default)]
pub struct StewardSystem;
impl RuntimeSystem for StewardSystem {
    fn name(&self) -> &str {
        "StewardSystem"
    }
    fn priority(&self) -> u32 {
        125
    }
    fn tick_interval(&self) -> u64 {
        if pass_slices() > 1 {
            1
        } else {
            PASS_TICKS
        }
    }
    fn tick(&mut self, world: &mut World, res: &mut SimResources) {
        // v5 M1b: a pass spans PASS_TICKS of the 1,440-tick day (300 ticks at 1,200 ticks/day).
        let period = res.day_scaled_ticks(PASS_TICKS);
        pass(
            world,
            res,
            res.current_tick % period,
            pass_slices().min(period),
        );
    }
}

/// `daylife.steward.pass_slices` (1 when the file is malformed), at most `PASS_TICKS`.
fn pass_slices() -> u64 {
    sim_core::rules::DaylifeRule::get()
        .map_or(1, |rule| u64::from(rule.steward.pass_slices.max(1)))
        .min(PASS_TICKS)
}

impl StewardSystem {
    /// The whole planning pass now, as one unsliced tick at the period's start (fixtures and replay
    /// checks that call the system directly).
    pub fn run_full_pass(&mut self, world: &mut World, res: &mut SimResources) {
        pass(world, res, 0, 1);
    }
}

/// Slice `phase` of `slices` of the planning pass (phase 0 also does the pass bookkeeping).
fn pass(world: &mut World, res: &mut SimResources, phase: u64, slices: u64) {
    {
        if res.rules.colony.is_none() {
            return;
        }
        // LOOP-D-teach: grace-window bookkeeping runs before any rule acts and in replay too, so a
        // replayed world reaches the same `need_since` as the live one.
        if phase == 0 && res.steward.enabled {
            let profile = std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1");
            let t0 = std::time::Instant::now();
            track_needs(world, res);
            let t1 = std::time::Instant::now();
            // Derived layout runs at the same phase for live and replayed commands.
            zone_growth::maybe_grow_zones(world, res);
            // Optional call-local telemetry (never enters decisions).
            if profile {
                eprintln!(
                    "MUX2_STEWARD_PHASE0 {{\"tick\":{},\"track_needs_ns\":{},\"grow_zones_ns\":{}}}",
                    res.current_tick,
                    nanos(t1.duration_since(t0)),
                    nanos(t1.elapsed())
                );
            }
        }
        if res.steward.replay {
            let pending = std::mem::take(&mut res.steward.pending);
            for (tick, command) in pending {
                if tick <= res.current_tick && !defence::source(&command) {
                    issue(world, res, command);
                } else {
                    res.steward.pending.push((tick, command));
                }
            }
            return;
        }
        if !res.steward.enabled || phase >= slices {
            return;
        }
        let Ok(data) = rules() else {
            return;
        };
        let count = data.rules.len() as u64;
        for (index, rule) in data.rules.iter().enumerate() {
            if index as u64 * slices / count.max(1) != phase {
                continue;
            }
            let mut profile = RuleProfile::new(res.current_tick, rule.id);
            if !res.steward.scope.permits(rule.scope) || !chieftain::permits_rule(res, rule) {
                profile.skip(true);
                continue;
            }
            // M-LOOP: extended rules (bills) without "집사가 더 많이" never fire, unless they have a
            // grace window; that window is checked below, counted from when the need appears.
            let graced = rule.extended && !res.steward.extended;
            if graced && rule.grace_ticks.is_none() {
                profile.skip(true);
                continue;
            }
            if res
                .steward
                .cooldowns
                .get(&rule.id)
                .is_some_and(|t| res.current_tick < *t)
            {
                profile.skip(false);
                continue;
            }
            profile.begin_plan();
            let commands = planning::plan(world, res, rule);
            profile.planned(commands.len());
            if graced {
                // LOOP-D-teach: the player gets `grace_ticks` from the first tick this rule found
                // work (a card asks meanwhile); the steward acts only after that.
                let grace = rule.grace_ticks.unwrap_or(0);
                let due = res
                    .steward
                    .need_since
                    .get(&rule.id)
                    .is_some_and(|since| res.current_tick.saturating_sub(*since) >= grace);
                if !due {
                    continue;
                }
            }
            for command in commands {
                let targets = lifecycle::targets(res, &command);
                if targets
                    .iter()
                    .any(|t| res.steward.vetoed(t, res.current_tick))
                {
                    profile.vetoed();
                    continue;
                }
                let accepted = issue(
                    world,
                    res,
                    Command::Steward {
                        rule: rule.id,
                        command: Box::new(command),
                    },
                );
                profile.issued(accepted);
            }
        }
    }
}
/// Record, for every rule waiting on a grace window, the first tick it found work; clear it once
/// there is none. Evaluated at the start of the steward tick, before any rule acts.
fn track_needs(world: &World, res: &mut SimResources) {
    let Ok(data) = rules() else {
        return;
    };
    for rule in &data.rules {
        if !(rule.extended && !res.steward.extended && rule.grace_ticks.is_some()) {
            continue;
        }
        if !chieftain::permits_rule(res, rule) {
            res.steward.need_since.remove(&rule.id);
            continue;
        }
        if !res.steward.scope.permits(rule.scope) {
            continue;
        }
        let start = std::time::Instant::now();
        let empty = planning::plan(world, res, rule).is_empty();
        if std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1") {
            eprintln!(
                "MUX2_STEWARD_TRACK_NEED {{\"tick\":{},\"rule\":{},\"plan_ns\":{},\"empty\":{}}}",
                res.current_tick,
                rule.id,
                nanos(start.elapsed()),
                empty
            );
        }
        if empty {
            res.steward.need_since.remove(&rule.id);
        } else {
            let tick = res.current_tick;
            res.steward.need_since.entry(rule.id).or_insert(tick);
        }
    }
}

fn issue(world: &mut World, res: &mut SimResources, command: Command) -> bool {
    let upgrade = match &command {
        Command::Steward { command, .. } => match command.as_ref() {
            Command::UpgradeBuilding { site } => Some(*site),
            _ => None,
        },
        _ => None,
    };
    let accepted = crate::commands::apply_and_log(world, res, command, res.current_tick).accepted;
    if accepted {
        if let Some(site) = upgrade {
            super::house_growth::note_upgrade(world, res, site);
        }
    }
    accepted
}

// Optional call-local telemetry: elapsed time and counters never enter simulation decisions.
struct RuleSample {
    tick: u64,
    rule: u16,
    start: std::time::Instant,
    plan_start: Option<std::time::Instant>,
    dispatch_start: Option<std::time::Instant>,
    plan_ns: u64,
    planned: usize,
    vetoed: usize,
    issued: usize,
    accepted: usize,
    skipped_scope: bool,
    skipped_cooldown: bool,
}
struct RuleProfile(Option<RuleSample>);
impl RuleProfile {
    fn new(tick: u64, rule: u16) -> Self {
        if std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() != Ok("1") {
            return Self(None);
        }
        Self(Some(RuleSample {
            tick,
            rule,
            start: std::time::Instant::now(),
            plan_start: None,
            dispatch_start: None,
            plan_ns: 0,
            planned: 0,
            vetoed: 0,
            issued: 0,
            accepted: 0,
            skipped_scope: false,
            skipped_cooldown: false,
        }))
    }
    fn skip(&mut self, scope: bool) {
        if let Some(sample) = self.0.as_mut() {
            sample.skipped_scope = scope;
            sample.skipped_cooldown = !scope;
        }
    }
    fn begin_plan(&mut self) {
        if let Some(sample) = self.0.as_mut() {
            sample.plan_start = Some(std::time::Instant::now());
        }
    }
    fn planned(&mut self, count: usize) {
        if let Some(sample) = self.0.as_mut() {
            let now = std::time::Instant::now();
            sample.plan_ns = sample
                .plan_start
                .map_or(0, |start| nanos(now.duration_since(start)));
            sample.dispatch_start = Some(now);
            sample.planned = count;
        }
    }
    fn vetoed(&mut self) {
        if let Some(sample) = self.0.as_mut() {
            sample.vetoed += 1;
        }
    }
    fn issued(&mut self, accepted: bool) {
        if let Some(sample) = self.0.as_mut() {
            sample.issued += 1;
            sample.accepted += usize::from(accepted);
        }
    }
}
fn nanos(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}
impl Drop for RuleProfile {
    fn drop(&mut self) {
        let Some(sample) = self.0.as_ref() else {
            return;
        };
        let now = std::time::Instant::now();
        let dispatch = sample
            .dispatch_start
            .map_or(0, |start| nanos(now.duration_since(start)));
        eprintln!(
            "MUX2_STEWARD_RULE_PROFILE {{\"tick\":{},\"rule\":{},\"total_ns\":{},\"plan_ns\":{},\"dispatch_ns\":{},\"planned\":{},\"vetoed\":{},\"issued\":{},\"accepted\":{},\"rejected\":{},\"skipped_scope\":{},\"skipped_cooldown\":{}}}",
            sample.tick, sample.rule, nanos(now.duration_since(sample.start)), sample.plan_ns, dispatch,
            sample.planned, sample.vetoed, sample.issued, sample.accepted, sample.issued - sample.accepted,
            sample.skipped_scope, sample.skipped_cooldown,
        );
    }
}
