//! M4 measurement (goal §10, F1–F9): knowledge in a colony probe run.
//!
//! Measurement only: reads the engine after each tick, never writes it. The
//! report is the `m4` block of the colony summary:
//! - `start`: the aggregate after tick 0 — the at-risk nodes (one holder) and
//!   their holder, the badge count, the era progress (F1);
//! - `daily`: one row per day end — per node `[practitioners, holders, status]`,
//!   the era progress ‰, adults, adult holders of flint knapping (F2), the top
//!   knapper's level (F8), the cumulative blade `(count, quality sum)` (F8), the
//!   seeded entries forgotten so far (F5), whether a once-known gate stood
//!   without a living adult practitioner while the colony had an order for it
//!   (F5 "stall"), clay pots made so far (F7);
//! - `discovered`: the first discovery tick of each node (chronicle);
//! - `learned`: every apprenticeship completion `[tick, learner, teacher, node]`;
//! - `teach_done_ticks`: the tick each apprenticeship order closed done (F3);
//! - `lost`: every `KnowledgeLost` `[tick, node, last holder]` (F10);
//! - `max_stall_days`: the longest run of consecutive stalled days (F5);
//! - `bytes_per_person`: the mean `Knowledge` size at the end (memory plan);
//! - `waits_end`: the orders waiting for a practitioner at the end
//!   (`[kind, a, b, node]`, as the bridge's `get_knowledge_waits`; F10), and
//!   `status_end`: every node's status code at the end.
use serde_json::{json, Value};
use sim_core::chronicle::ChronicleKind;
use sim_core::colony::knowledge::{self, defs, gates, Knowledge, TechStatus};
use sim_core::colony::{Designation, ItemKind, RecipeKind, SkillKind, Skills};
use sim_core::components::Child;
use sim_engine::SimEngine;

const DAY: u64 = 1_440;

/// Per-run observer (see the module header).
#[derive(Debug, Default)]
pub struct KnowledgeWatch {
    start: Value,
    daily: Vec<Value>,
    stall_run: u64,
    max_stall: u64,
    teach_done: u64,
    teach_done_ticks: Vec<u64>,
    /// Owner decision Q-K1 (step 44): per node, the gated-craft total seen yesterday, the last day of gated use, the
    /// first day of the current run of the warning card, and the status yesterday.
    gate_crafts: Vec<u64>,
    gate_last_use: Vec<Option<u64>>,
    gate_card_since: Vec<Option<u64>>,
    gate_status: Vec<TechStatus>,
    /// `[day, node, used within 16 d, card lead in days (null = no card)]` for every loss.
    gate_lost: Vec<Value>,
}

/// Owner decision Q-K1: the gated work done with node `node` so far: crafts of its gated recipes (total), and
/// whether a mark of a gated designation or a site of a gated blueprint stands now.
fn gated_use(engine: &SimEngine, node: &sim_core::colony::knowledge::KnowledgeDef) -> (u64, bool) {
    use sim_core::colony::knowledge::Gate;
    let res = &engine.resources;
    let mut crafts = 0;
    let mut standing = false;
    let mut sites = None;
    for gate in &node.gates {
        match gate {
            Gate::Recipe(r) => {
                crafts += res
                    .colony
                    .tallies
                    .craft_quality
                    .iter()
                    .filter(|((_, code), _)| *code == r.code())
                    .map(|(_, (c, _))| *c)
                    .sum::<u64>();
            }
            Gate::Designation(d) => standing |= res.colony.designations.values().any(|m| m == d),
            Gate::Workshop(k) | Gate::Blueprint(k) => {
                standing |= sites
                    .get_or_insert_with(|| {
                        sim_systems::runtime::jobs::items::colony_sites(&engine.world)
                    })
                    .values()
                    .any(|v| v.site.kind == *k);
            }
            _ => {}
        }
    }
    (crafts, standing)
}

fn blade_quality(engine: &SimEngine) -> (u64, u64) {
    engine
        .resources
        .colony
        .tallies
        .craft_quality
        .iter()
        .filter(|((_, r), _)| *r == RecipeKind::KnapBlade.code())
        .fold((0, 0), |(n, s), (_, (c, q))| (n + c, s + q))
}

/// Whether a gate of a node that was once held now has no living adult
/// practitioner while the colony has an order that needs it (a bill with work
/// left, a site, or a mark).
fn stalled(engine: &SimEngine) -> bool {
    let res = &engine.resources;
    let c = &res.colony;
    let g = gates();
    let known_once = |mask: knowledge::KnowledgeMask| {
        knowledge::ids_of(mask).any(|id| {
            c.tech
                .states
                .get(usize::from(id))
                .is_some_and(|s| s.status != TechStatus::Unknown)
        })
    };
    let missing = |mask: knowledge::KnowledgeMask| {
        mask != 0
            && known_once(mask)
            && !sim_systems::runtime::knowledge::anyone_practises(&engine.world, mask)
    };
    let bills = c
        .workshops
        .values()
        .flat_map(|s| s.bills.iter())
        .any(|b| !b.suspended && b.remaining() != Some(0) && missing(g.recipe(b.recipe)));
    let sites = sim_systems::runtime::jobs::items::colony_sites(&engine.world)
        .values()
        .any(|v| missing(g.build(v.site.kind)));
    let marks = [Designation::Quarry, Designation::Dig, Designation::ClayPit]
        .into_iter()
        .any(|d| c.designations.values().any(|m| *m == d) && missing(g.designation(d)));
    bills || sites || marks
}

impl KnowledgeWatch {
    /// A fresh observer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe the state after one tick.
    pub fn after_tick(&mut self, engine: &SimEngine) {
        let res = &engine.resources;
        let now = res.current_tick;
        if res.rules.colony.and_then(|c| c.knowledge).is_none() {
            return;
        }
        let tech = &res.colony.tech;
        // F3: an order closes done when its learner practises the node (by
        // sessions or because the learner heard it at the fire first).
        if res.colony.tallies.teach_done > self.teach_done {
            self.teach_done = res.colony.tallies.teach_done;
            self.teach_done_ticks.push(now);
        }
        if now == 0 {
            let at_risk: Vec<Value> = tech
                .states
                .iter()
                .enumerate()
                .filter(|(_, s)| s.status == TechStatus::AtRisk)
                .map(|(i, s)| json!([defs().nodes[i].name, s.names.first()]))
                .collect();
            self.start = json!({
                "at_risk": at_risk,
                "badge": tech.at_risk(),
                "progress": tech.progress_permille,
                "adults": tech.adults,
            });
        }
        if !(now + 1).is_multiple_of(DAY) {
            return;
        }
        let knap = knowledge::id("flint_knapping").unwrap_or(0);
        let knappers = engine
            .world
            .query::<&Knowledge>()
            .without::<&Child>()
            .iter()
            .filter(|(_, k)| k.practises(knap))
            .count();
        let top_knap = engine
            .world
            .query::<&Skills>()
            .iter()
            .map(|(_, s)| s.level(SkillKind::Knap))
            .max()
            .unwrap_or(0);
        let stall = stalled(engine);
        if stall {
            self.stall_run += 1;
            self.max_stall = self.max_stall.max(self.stall_run);
        } else {
            self.stall_run = 0;
        }
        let nodes: Vec<Value> = tech
            .states
            .iter()
            .map(|s| json!([s.practitioners, s.holders, s.status.code()]))
            .collect();
        let conditions = sim_systems::runtime::knowledge::discover::conditions(&engine.world, res);
        let mut daily = json!({
            "day": (now + 1) / DAY,
            "nodes": nodes,
            "progress": tech.progress_permille,
            "adults": tech.adults,
            "knappers": knappers,
            "top_knap": top_knap,
            "blades": blade_quality(engine),
            "forgotten_seeded": res.colony.tallies.forgotten_seeded,
            "stall": stall,
            "clay_pots": res.colony.item_ledger.crafted_of(ItemKind::ClayPot),
            "raw_pots": res.colony.item_ledger.crafted_of(ItemKind::RawPot),
            "clay": res.colony.item_ledger.created_of(ItemKind::Clay),
            "ground_axes": res.colony.item_ledger.crafted_of(ItemKind::GroundAxe),
            "conditions": conditions.words()[0],
        });
        if conditions.upper() != [0, 0] {
            daily["conditions_upper"] = json!(conditions.upper());
        }
        let conditions_high = conditions.words()[1];
        if conditions_high != 0 {
            daily["conditions_high"] = json!(conditions_high);
        }
        self.daily.push(daily);
        self.gate_day(engine, (now + 1) / DAY);
    }

    /// Owner decision Q-K1 (step 44), once per day end: gated use and the warning card (alert technique_at_risk:
    /// practitioners == 1, or 1-2 holders and practitioners 0) per node; a node newly Lost is recorded with whether it
    /// was used in the 16 days before and how long the card had been shown.
    fn gate_day(&mut self, engine: &SimEngine, day: u64) {
        let d = defs();
        let tech = &engine.resources.colony.tech;
        let n = d.nodes.len();
        if self.gate_status.len() != n {
            self.gate_crafts = vec![0; n];
            self.gate_last_use = vec![None; n];
            self.gate_card_since = vec![None; n];
            self.gate_status = vec![TechStatus::Unknown; n];
        }
        for (i, node) in d.nodes.iter().enumerate() {
            let (crafts, standing) = gated_use(engine, node);
            if crafts > self.gate_crafts[i] || standing {
                self.gate_last_use[i] = Some(day);
            }
            self.gate_crafts[i] = crafts;
            let Some(state) = tech.states.get(i) else {
                continue;
            };
            let card = state.practitioners == 1
                || (state.practitioners == 0 && (1..=2).contains(&state.holders));
            if state.status == TechStatus::Lost && self.gate_status[i] != TechStatus::Lost {
                let used = self.gate_last_use[i].is_some_and(|u| day.saturating_sub(u) <= 16);
                let lead = self.gate_card_since[i].map(|s| day.saturating_sub(s));
                self.gate_lost.push(json!([day, node.name, used, lead]));
            }
            if card {
                self.gate_card_since[i].get_or_insert(day);
            } else {
                self.gate_card_since[i] = None;
            }
            self.gate_status[i] = state.status;
        }
    }

    /// The `m4` block (see the module header).
    pub fn report(&self, engine: &SimEngine) -> Value {
        let res = &engine.resources;
        let mut discovered = serde_json::Map::new();
        let mut learned = Vec::new();
        let mut lost = Vec::new();
        let mut at_risk = Vec::new();
        for e in res.chronicle.entries() {
            let name = usize::try_from(e.value)
                .ok()
                .and_then(|i| defs().nodes.get(i))
                .map_or("?", |n| n.name.as_str());
            match e.kind {
                ChronicleKind::KnowledgeDiscovered => {
                    discovered.entry(name.to_string()).or_insert(json!(e.tick));
                }
                ChronicleKind::KnowledgeLearned => {
                    learned.push(json!([e.tick, e.subject, e.other, name]));
                }
                ChronicleKind::KnowledgeLost => lost.push(json!([e.tick, name, e.subject])),
                ChronicleKind::KnowledgeAtRisk => at_risk.push(json!([e.tick, name, e.subject])),
                _ => {}
            }
        }
        let sizes: Vec<usize> = engine
            .world
            .query::<&Knowledge>()
            .iter()
            .map(|(_, k)| k.bytes())
            .collect();
        let t = &res.colony.tallies;
        json!({
            "start": self.start,
            "daily": self.daily,
            "discovered": discovered,
            "learned": learned,
            "lost": lost,
            // Owner decision Q-K1: [day, node, used within 16 d, card lead days]; gated = used, or warned < 3 d.
            "lost_gate": self.gate_lost,
            "lost_gated_count": self.gate_lost.iter().filter(|r| r[2].as_bool() == Some(true) || r[3].as_u64().is_none_or(|lead| lead < 3)).count(),
            "at_risk_events": at_risk,
            "max_stall_days": self.max_stall,
            "teach_done_ticks": self.teach_done_ticks,
            "teach": {"orders_open": res.colony.teach_orders.len(), "done": t.teach_done, "cancelled": t.teach_cancelled, "sessions": t.teach_sessions},
            "oral": {"gathered": t.oral_gathered, "tellings": t.oral_tellings, "learned": t.oral_learned, "rehearsed": t.oral_rehearsed},
            "forgotten": t.forgotten,
            "forgotten_seeded": t.forgotten_seeded,
            "observed": t.observed,
            "discoveries": t.discoveries,
            "tools_broken": t.tools_broken,
            "ford_tiles": t.ford_tiles,
            "bytes_per_person": if sizes.is_empty() { 0 } else { sizes.iter().sum::<usize>() / sizes.len() },
            "waits_end": sim_bridge::ffi::collect_knowledge_waits(&engine.world, res)
                .iter()
                .map(|w| json!([w.kind, w.a, w.b, defs().get(w.node).map_or("?", |n| n.name.as_str())]))
                .collect::<Vec<_>>(),
            "status_end": res.colony.tech.states.iter().map(|s| s.status.code()).collect::<Vec<_>>(),
            "node_names": defs().nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod c1_json_tests {
    use super::*;
    use sim_core::colony::{ItemSpec, ItemStack};

    #[test]
    fn c1_probe_knowledge_daily_report_preserves_high_discovery_conditions() {
        let mut engine = crate::colony_engine(0);
        engine.resources.current_tick = DAY - 1;
        engine.resources.colony.ground_items.clear();
        let mut watch = KnowledgeWatch::new();
        watch.after_tick(&engine);
        let low_report = watch.report(&engine);
        assert!(low_report["daily"][0].get("conditions_high").is_none());

        let hide_working = knowledge::id("hide_working").expect("base knowledge");
        let leather = knowledge::id("leather_armor").expect("upper-word node");
        assert!(leather >= 64);
        let mut personal = Knowledge::default();
        personal.set(hide_working, 1000, knowledge::Source::Seeded, 0);
        engine.world.spawn((personal,));
        engine.resources.colony.zone_of_tile.insert((2, 2), 1);
        engine.resources.colony.ground_items.insert(
            (2, 2),
            ItemStack::of(ItemSpec::raw(ItemKind::Hide, None), 3),
        );
        let expected =
            sim_systems::runtime::knowledge::discover::conditions(&engine.world, &engine.resources);
        assert!(expected > knowledge::KnowledgeMask::from(u128::from(u64::MAX)));
        assert_ne!(expected & knowledge::bit(leather), 0);
        watch.after_tick(&engine);
        let report = watch.report(&engine);
        let sampled = &report["daily"][1];
        let reconstructed = knowledge::KnowledgeMask::from_words([
            sampled["conditions"].as_u64().expect("low word"),
            sampled["conditions_high"].as_u64().unwrap_or(0),
            sampled["conditions_upper"][0].as_u64().unwrap_or(0),
            sampled["conditions_upper"][1].as_u64().unwrap_or(0),
        ]);
        assert_eq!(reconstructed, expected);
        let bytes = serde_json::to_vec(&report).expect("complete sampled report JSON");
        let reloaded: Value = serde_json::from_slice(&bytes).expect("JSON readback");
        assert_eq!(reloaded, report);
    }
}
