//! TechAggregateSystem: counts each node's practitioners and holders, sets its state, warns of risk and loss, and computes the era progress.
//!
//! Priority: 164 (`TECH_AGGREGATE_PRIORITY`). Interval: 240 ticks (fixed; `KnowledgeRule::aggregate_interval` must match — a test checks). Gate: `ColonyRule::knowledge`.
//! Reads: `Agent`, `Child`, `Knowledge`; `rules` (knowledge, calendar), `current_tick`
//! Writes: `SimResources.colony.tech` (states, era progress, version), `chronicle`
//! Events: chronicle `KnowledgeAtRisk` (subject the one holder, value the node id), `KnowledgeLost` (subject the last holder, value the node id)
//!
//! M4 goal 3.4 (ADR 0026). Per node: **holders** are living people at or
//! above its threshold; **practitioners** the adult holders who used it (or
//! gained it) within `practice_days`. A technique with only rusty
//! holders is `AtRisk` with zero full holders. It is `Lost` once the last
//! rusty holder is gone. A lone full holder is also `AtRisk`. Otherwise
//! `Stable` needs `stable_at` practitioners and the rest are `Known`.
//! `names` records up to five practitioners, full holders, or rusty holders
//! in that order of preference, each ordered by `AgentId`.
//!
//! Each era's progress divides living adult coverage by its authored marker weights.
//! Empty eras stay at zero; unavailable markers do not add a hidden denominator.
//! The era steps up on that progress but steps down only as far as the same
//! progress counted over two `practice_days` windows allows: a seasonal lapse
//! must last one full window below the threshold before the era falls, while a
//! death or forgotten knowledge (no holder) lowers both measures at once.
use hecs::World;
use sim_core::chronicle::{ChronicleEntry, ChronicleKind};
use sim_core::colony::knowledge::{defs, Knowledge, TechAggregate, TechState, TechStatus};
use sim_core::components::{Agent, AgentId, Child};
use sim_engine::{RuntimeSystem, SimResources};

use super::rule;

/// Priority of [`TechAggregateSystem`].
pub const TECH_AGGREGATE_PRIORITY: u32 = 164;

/// See the module header.
#[derive(Debug, Default)]
pub struct TechAggregateSystem;

/// Compute the aggregate of `world` now, against the previous one (`prev`).
/// Returns the new aggregate and the chronicle entries of its transitions.
pub fn compute(
    world: &World,
    res: &SimResources,
    prev: &TechAggregate,
) -> (TechAggregate, Vec<ChronicleEntry>) {
    let tick = res.current_tick;
    let d = defs();
    let window = rule(res).map_or(0, |r| r.practice_days);
    let today = sim_core::colony::knowledge::day_of(tick);
    let stable_at = rule(res).map_or(3, |r| r.stable_at);
    let retention = sim_core::rules::KnowledgeRule::retention();
    let mut rows: Vec<(AgentId, bool, Knowledge)> = world
        .query::<(&Agent, &Knowledge, Option<&Child>)>()
        .iter()
        .map(|(_, (a, k, c))| (a.id, c.is_none(), k.clone()))
        .collect();
    rows.sort_by_key(|r| r.0);
    let adults = world.query::<&Agent>().without::<&Child>().iter().count() as u32;
    let mut out = TechAggregate {
        states: Vec::with_capacity(d.nodes.len()),
        adults: u16::try_from(adults).unwrap_or(u16::MAX),
        ..prev.clone()
    };
    out.states.clear();
    let mut events = Vec::new();
    let mut weighted = vec![0u64; d.eras.eras.len()];
    let mut weighted_held = vec![0u64; d.eras.eras.len()];
    let mut totals = vec![0u64; d.eras.eras.len()];
    let mut held_names = std::collections::BTreeSet::new();
    for node in &d.nodes {
        let mut holders = Vec::new();
        let mut rusty = Vec::new();
        let rusty_min = retention.rusty_threshold(node.threshold);
        let mut practitioners = Vec::new();
        let mut held = 0u64;
        for (id, adult, k) in &rows {
            if !k.practises(node.id) {
                if k.proficiency(node.id) >= rusty_min {
                    rusty.push(*id);
                }
                continue;
            }
            holders.push(*id);
            let idle = k
                .get(node.id)
                .map(|e| u64::from(today.saturating_sub(e.last_used)));
            if *adult && idle.is_some_and(|days| days <= window) {
                practitioners.push(*id);
            }
            if *adult && idle.is_some_and(|days| days <= window.saturating_mul(2)) {
                held += 1;
            }
        }
        let before = prev
            .states
            .get(usize::from(node.id))
            .cloned()
            .unwrap_or_default();
        let status = match holders.len() {
            0 if !rusty.is_empty() => TechStatus::AtRisk,
            0 if before.status != TechStatus::Unknown => TechStatus::Lost,
            0 => TechStatus::Unknown,
            1 => TechStatus::AtRisk,
            _ if practitioners.len() >= usize::from(stable_at) => TechStatus::Stable,
            _ => TechStatus::Known,
        };
        let names: Vec<AgentId> = if !practitioners.is_empty() {
            &practitioners
        } else if !holders.is_empty() {
            &holders
        } else {
            &rusty
        }
        .iter()
        .take(5)
        .copied()
        .collect();
        let changed = status != before.status;
        // Chronicle entries record entry into AtRisk and the transition from
        // one full holder to rusty. The first measurement establishes state.
        if (changed || (before.holders > 0 && holders.is_empty()))
            && status == TechStatus::AtRisk
            && !prev.states.is_empty()
        {
            if let Some(holder) = holders.first().or_else(|| rusty.first()) {
                events.push(
                    ChronicleEntry::new(tick, ChronicleKind::KnowledgeAtRisk)
                        .subject(*holder)
                        .value(i64::from(node.id)),
                );
            }
        }
        if changed && status == TechStatus::Lost {
            let mut entry =
                ChronicleEntry::new(tick, ChronicleKind::KnowledgeLost).value(i64::from(node.id));
            if let Some(last) = before.names.first() {
                entry = entry.subject(*last);
            }
            events.push(entry);
        }
        if node.marker_weight > 0 {
            let order = usize::from(node.era.code());
            if order < totals.len() {
                let weight = u64::from(node.marker_weight);
                totals[order] += weight;
                if adults > 0 {
                    let coverage =
                        (1000 * practitioners.len() as u64 / u64::from(adults)).min(1000);
                    weighted[order] += weight * coverage;
                    weighted_held[order] += weight * (1000 * held / u64::from(adults)).min(1000);
                }
            }
        }
        if !holders.is_empty() {
            held_names.insert(node.name.as_str());
        }
        out.states.push(TechState {
            practitioners: u16::try_from(practitioners.len()).unwrap_or(u16::MAX),
            holders: u16::try_from(holders.len()).unwrap_or(u16::MAX),
            status,
            last_change_tick: if changed {
                tick
            } else {
                before.last_change_tick
            },
            names,
        });
    }
    out.era_progress = weighted
        .iter()
        .zip(&totals)
        .map(|(weight, total)| u16::try_from(weight / total.max(&1)).unwrap_or(1000))
        .collect();
    let held_progress: Vec<u16> = weighted_held
        .iter()
        .zip(&totals)
        .map(|(weight, total)| u16::try_from(weight / total.max(&1)).unwrap_or(1000))
        .collect();
    // Up on the live progress; down only as far as the two-window progress allows.
    out.current_era = d
        .eras
        .current(&out.era_progress)
        .max(d.eras.current(&held_progress).min(prev.current_era));
    // FRAME1 F2: an era's RON advance rule (adults + key techniques held) also reaches it.
    // shortcut: not sticky — losing adults or a key technique drops back; add a hold if eras flicker in the probe.
    if let Some(reached) = d
        .eras
        .advanced(out.adults, |name| held_names.contains(name))
    {
        out.current_era = out.current_era.max(reached);
    }
    // FRAME1 F5 (D-PLAY0-61): an era reached proper holds unless adults fall below its RON hold share.
    // shortcut: no "10 days below" timer (needs saved state); add one if a collapse should take time to show.
    if !prev.era_progress.is_empty()
        && prev.current_era.1 == 2
        && out.current_era < prev.current_era
    {
        let held = d
            .eras
            .eras
            .iter()
            .find(|era| era.order == prev.current_era.0)
            .and_then(|era| era.advance.as_ref())
            .is_some_and(|a| {
                u32::from(out.adults) * 1000 >= u32::from(a.min_adults) * u32::from(a.hold_permille)
            });
        if held {
            out.current_era = prev.current_era;
        }
    }
    // The historical scalar remains the first post-founder era's progress.
    out.progress_permille = out.era_progress.get(1).copied().unwrap_or(0);
    // The first measurement establishes an era; only later measurements can change it.
    if !prev.era_progress.is_empty() && out.current_era != prev.current_era {
        events.push(
            ChronicleEntry::new(tick, ChronicleKind::EraChanged)
                .cause(u32::from(out.current_era.1))
                .value(i64::from(out.current_era.0)),
        );
    }
    if out.states != prev.states
        || out.progress_permille != prev.progress_permille
        || out.adults != prev.adults
        || out.era_progress != prev.era_progress
        || out.current_era != prev.current_era
    {
        out.version = prev.version + 1;
    }
    (out, events)
}

impl RuntimeSystem for TechAggregateSystem {
    fn name(&self) -> &str {
        "TechAggregateSystem"
    }

    fn priority(&self) -> u32 {
        TECH_AGGREGATE_PRIORITY
    }

    fn tick_interval(&self) -> u64 {
        240
    }

    fn tick(&mut self, world: &mut World, resources: &mut SimResources) {
        if rule(resources).is_none() {
            return;
        }
        let before = resources.colony.tech.current_era.0;
        let measured = !resources.colony.tech.era_progress.is_empty();
        let (next, events) = compute(world, resources, &resources.colony.tech);
        let after = next.current_era.0;
        resources.colony.tech = next;
        for e in events {
            resources.chronicle.push(e);
        }
        // FRAME1 F5: rising into an era reveals its new crafts (eras.ron `reveals`), once per rise.
        if measured && after > before {
            let names: Vec<String> = defs()
                .eras
                .eras
                .iter()
                .filter(|era| era.order > before && era.order <= after)
                .flat_map(|era| era.reveals.iter().cloned())
                .collect();
            for name in names {
                super::discover::reveal(world, resources, &name);
            }
        }
    }
}

#[cfg(test)]
mod warning_boundary_tests {
    use super::compute;
    use sim_core::chronicle::ChronicleKind;
    use sim_core::colony::knowledge::{
        id, Knowledge, Source, TechAggregate, TechStatus, DAY_TICKS,
    };
    use sim_core::components::Agent;

    fn state(
        world: &hecs::World,
        day: u64,
        prev: &TechAggregate,
    ) -> (TechAggregate, Vec<ChronicleKind>) {
        let mut res = sim_engine::SimResources::new(4, 4, sim_core::MaterialRegistry::new());
        res.rules = sim_core::rules::WorldRules::colony(0);
        res.current_tick = day * DAY_TICKS;
        let (out, events) = compute(world, &res, prev);
        (out, events.into_iter().map(|e| e.kind).collect())
    }

    /// D-CONTENT1-18 s3: the three visible signals. Card `knowledge_risk` <- alert `technique_at_risk`
    /// (ui facts techniques: practitioners == 1); HUD badge <- status AtRisk (holders == 1); chronicle line
    /// <- KnowledgeAtRisk (any entry into AtRisk after the first measurement).
    #[test]
    fn lone_discoverer_and_unpractised_holders_warnings() {
        let adze = id("adze").expect("adze");
        let empty = hecs::World::new();
        let (first, _) = state(&empty, 20, &TechAggregate::default());
        // A lone discoverer on day 20: practitioners 1 (card), AtRisk (badge), KnowledgeAtRisk (chronicle).
        let mut world = hecs::World::new();
        let mut k = Knowledge::default();
        k.set(adze, 500, Source::Discovered, 20 * DAY_TICKS);
        let lone = world.spawn((Agent { id: 1 }, k));
        let (now, events) = state(&world, 20, &first);
        let s = &now.states[usize::from(adze)];
        assert_eq!(
            (s.status, s.holders, s.practitioners),
            (TechStatus::AtRisk, 1, 1)
        );
        assert!(events.contains(&ChronicleKind::KnowledgeAtRisk));
        // Day 27: still held, not practised for 7 days: practitioners 0 -> no card; badge stays (AtRisk).
        let (later, _) = state(&world, 27, &now);
        let s = &later.states[usize::from(adze)];
        assert_eq!(
            (s.status, s.holders, s.practitioners),
            (TechStatus::AtRisk, 1, 0)
        );
        // Two unpractised holders: Known, practitioners 0 -> no card, no badge, no chronicle line.
        let mut k2 = Knowledge::default();
        k2.set(adze, 500, Source::Discovered, 20 * DAY_TICKS);
        world.spawn((Agent { id: 2 }, k2));
        let (two, events) = state(&world, 27, &later);
        let s = &two.states[usize::from(adze)];
        assert_eq!(
            (s.status, s.holders, s.practitioners),
            (TechStatus::Known, 2, 0)
        );
        assert!(!events.contains(&ChronicleKind::KnowledgeAtRisk));
        // An existing technique is rusty without a full holder and becomes
        // lost only when its final work-eligible holder drops below the band.
        for (_, held) in world.query::<&mut Knowledge>().iter() {
            let threshold = sim_core::colony::knowledge::defs().threshold(adze);
            let rusty = sim_core::rules::KnowledgeRule::retention().rusty_threshold(threshold);
            held.set(adze, rusty, Source::Discovered, 27 * DAY_TICKS);
        }
        let (rusty, events) = state(&world, 27, &two);
        let s = &rusty.states[usize::from(adze)];
        assert_eq!(
            (s.status, s.holders, s.practitioners),
            (TechStatus::AtRisk, 0, 0)
        );
        assert!(events.contains(&ChronicleKind::KnowledgeAtRisk));
        for (_, held) in world.query::<&mut Knowledge>().iter() {
            held.set(adze, 1, Source::Discovered, 27 * DAY_TICKS);
        }
        let (lost, events) = state(&world, 27, &rusty);
        assert_eq!(lost.states[usize::from(adze)].status, TechStatus::Lost);
        assert!(events.contains(&ChronicleKind::KnowledgeLost));
        let _ = lone;
    }
}
