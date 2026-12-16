//! M5.5 measurement (goal §10, F1–F9): flight, wounds, quarrel causes, pressure overlap and population in a colony
//! probe run.
//!
//! Measurement only: reads the engine after each tick, never writes it. The report is the `m55` block of the colony
//! summary:
//! - `flight`: flight episodes (F2c). An episode begins when an undrafted adult outside a roofed room is within
//!   `flee_tiles` of a hunting or biting wolf and was not in the tick before; it **moved away** when, within 30 ticks,
//!   the person stands farther from the wolf's tile at the episode's start than where they stood then (or inside a
//!   roofed room). `episodes`, `moved_away`;
//! - `min_hp`: the lowest hit points any person had while wolves were on the map (100 = untouched; F2b), and
//!   `wolf_deaths` (combat deaths while wolves were on the map);
//! - `quarrels`: each quarrel `{tick, a, b, cause, resolved, reason}` checked by `mood::check_cause` with a 2-day
//!   window (F6), at the end of the run;
//! - `overlap`: minor pressures that began during a major or within 2 days after one ended (F1);
//! - `apparel`: people wearing a top (hide wrap or fur cloak) at the end of day 30 and at the end (F4);
//! - `population`: people at the start and at the end, the most at once and the fewest after day 1 (F1, F7);
//! - `neighbours`: the two neighbours at the end, every wave `{id, neighbour, day, arrived, size, answer, joined,
//!   neolithic_practitioners}` (a migrant who brought a Neolithic node at or above its threshold, F7), every caravan
//!   `{id, neighbour, day, arrived, trades, goods_left}`, the neighbours' tallies, and the eureka discoveries
//!   (chronicle `Eureka`: day, node, artifact; F8).
use serde_json::{json, Value};
use sim_core::chronicle::ChronicleKind;
use sim_core::colony::people::Drafted;
use sim_core::components::{Agent, AgentId, BodyHealth, Child, Position};
use sim_engine::SimEngine;
use std::collections::{BTreeMap, BTreeSet};

/// Ticks a flight episode has to show movement away (goal §10 F2).
const EPISODE_TICKS: u64 = 30;

/// One open flight episode: start tick, the person's tile then, the wolf's tile then.
type Episode = (u64, (u32, u32), (u32, u32));

/// Per-run observer (see the module header).
#[derive(Debug, Default)]
pub struct M55Watch {
    open: BTreeMap<AgentId, Episode>,
    in_range: BTreeSet<AgentId>,
    episodes: u64,
    moved_away: u64,
    min_hp: Option<f64>,
    wolf_deaths: u64,
    combat_seen: u64,
    start_people: Option<u64>,
    most_people: u64,
    fewest_people: Option<u64>,
    wave_arrived: BTreeMap<u32, u64>,
    wearers_day30: Option<u64>,
    caravan_arrived: BTreeMap<u32, u64>,
    caravan_offered: BTreeMap<u32, Value>,
}

/// People wearing a top (hide wrap or fur cloak).
fn wearers(engine: &SimEngine) -> u64 {
    engine
        .world
        .query::<&sim_core::colony::people::Apparel>()
        .iter()
        .count() as u64
}

fn cheb(a: (u32, u32), b: (u32, u32)) -> u32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

impl M55Watch {
    /// A fresh observer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe the engine after a tick.
    pub fn after_tick(&mut self, engine: &SimEngine) {
        let res = &engine.resources;
        if res.rules.colony.is_none() {
            return;
        }
        let tick = res.current_tick;
        let people = engine.world.query::<&Agent>().iter().count() as u64;
        self.start_people.get_or_insert(people);
        self.most_people = self.most_people.max(people);
        if tick >= sim_core::rules::COLONY_TICKS_PER_DAY {
            self.fewest_people = Some(self.fewest_people.map_or(people, |f| f.min(people)));
        }
        for w in &res.colony.neighbours.waves {
            if matches!(
                w.state,
                sim_core::colony::neighbours::VisitState::Waiting { .. }
            ) {
                self.wave_arrived.entry(w.id).or_insert(tick);
            }
        }
        for c in &res.colony.neighbours.caravans {
            if matches!(
                c.state,
                sim_core::colony::neighbours::VisitState::Waiting { .. }
            ) {
                self.caravan_arrived.entry(c.id).or_insert(tick);
                self.caravan_offered.entry(c.id).or_insert_with(|| {
                    json!(c
                        .goods
                        .iter()
                        .map(|g| json!([g.kind.name(), g.count, g.quality]))
                        .collect::<Vec<_>>())
                });
            }
        }
        if tick + 1 == 30 * sim_core::rules::COLONY_TICKS_PER_DAY {
            self.wearers_day30 = Some(wearers(engine));
        }
        let Some(rule) = sim_systems::runtime::wildlife::rule(res) else {
            return;
        };
        let wolves_here = res.colony.wildlife.wolves().next().is_some();
        // Combat deaths while wolves are on the map (a bite killed someone).
        let combat = res.tallies.deaths_combat;
        if wolves_here && combat > self.combat_seen {
            self.wolf_deaths += combat - self.combat_seen;
        }
        self.combat_seen = combat;
        if wolves_here {
            for (_, h) in engine.world.query::<&BodyHealth>().iter() {
                self.min_hp = Some(self.min_hp.map_or(h.hp, |m: f64| m.min(h.hp)));
            }
        }
        let threats = sim_systems::runtime::wildlife::flee::threats(res);
        // Close the open episodes that moved away or ran out of time.
        let pos_of: BTreeMap<AgentId, (u32, u32)> = engine
            .world
            .query::<(&Agent, &Position)>()
            .iter()
            .map(|(_, (a, p))| (a.id, (p.x, p.y)))
            .collect();
        let mut closed = Vec::new();
        for (&id, &(start, from, wolf)) in &self.open {
            let Some(&now) = pos_of.get(&id) else {
                closed.push((id, false));
                continue;
            };
            let away =
                cheb(now, wolf) > cheb(from, wolf) || sim_systems::runtime::rooms::roofed(res, now);
            if away {
                closed.push((id, true));
            } else if tick.saturating_sub(start) >= EPISODE_TICKS {
                closed.push((id, false));
            }
        }
        for (id, ok) in closed {
            self.open.remove(&id);
            if ok {
                self.moved_away += 1;
            }
        }
        // New episodes: undrafted adults outside roofed rooms within reach of a threat.
        let mut now_in: BTreeSet<AgentId> = BTreeSet::new();
        if !threats.is_empty() {
            for (_, (a, p, drafted)) in engine
                .world
                .query::<(&Agent, &Position, Option<&Drafted>)>()
                .without::<&Child>()
                .iter()
            {
                let at = (p.x, p.y);
                if drafted.is_some() || sim_systems::runtime::rooms::roofed(res, at) {
                    continue;
                }
                let Some(&(_, wolf)) = threats
                    .iter()
                    .filter(|(_, w)| cheb(*w, at) <= rule.flee_tiles)
                    .min_by_key(|(id, w)| (cheb(*w, at), *id))
                else {
                    continue;
                };
                now_in.insert(a.id);
                if !self.in_range.contains(&a.id) && !self.open.contains_key(&a.id) {
                    self.open.insert(a.id, (tick, at, wolf));
                    self.episodes += 1;
                }
            }
        }
        self.in_range = now_in;
    }

    /// The `m55` block.
    pub fn report(&self, engine: &SimEngine) -> Value {
        let res = &engine.resources;
        let chronicle = &res.chronicle;
        let window = res.rules.calendar.days_to_ticks(2);
        let mut resolved = 0u64;
        let quarrels: Vec<Value> = (0..chronicle.len() as u32)
            .filter_map(|i| chronicle.entry(i).map(|e| (i, *e)))
            .filter(|(_, e)| e.kind == ChronicleKind::Quarrel && e.cause >= 1)
            .map(|(i, e)| {
                let check = sim_systems::runtime::mood::check_cause(chronicle, i, window);
                if check.is_ok() {
                    resolved += 1;
                }
                json!({"tick": e.tick, "a": e.subject, "b": e.other, "cause": e.cause - 1,
                    "resolved": check.is_ok(), "reason": check.err()})
            })
            .collect();
        // Minor pressures begun during a major or within 2 days after one ended.
        let begun: Vec<_> = res.colony.story.begun().copied().collect();
        let overlap: Vec<Value> = begun
            .iter()
            .filter(|p| !p.kind.is_major())
            .filter(|p| {
                begun.iter().any(|m| {
                    m.kind.is_major()
                        && p.start_day >= m.start_day
                        && p.start_day < m.end_day.saturating_add(2)
                })
            })
            .map(|p| json!({"kind": p.kind.name(), "start_day": p.start_day}))
            .collect();
        let people = engine.world.query::<&Agent>().iter().count() as u64;
        let nb = &res.colony.neighbours;
        let defs = sim_core::colony::knowledge::defs();
        let waves: Vec<Value> = nb
            .waves
            .iter()
            .map(|w| {
                let practitioners = w
                    .people
                    .iter()
                    .flat_map(|p| p.knowledge.iter())
                    .filter(|(id, pm)| {
                        defs.get(*id).is_some_and(|d| {
                            d.era == sim_core::colony::knowledge::Era::Neolithic && *pm >= d.threshold
                        })
                    })
                    .count();
                json!({"id": w.id, "neighbour": w.neighbour, "day": w.day, "arrived": self.wave_arrived.get(&w.id),
                    "size": w.people.len(), "answer": w.answer.map(|a| format!("{a:?}")), "joined": w.joined.len(),
                    "neolithic_practitioners": practitioners})
            })
            .collect();
        let caravans: Vec<Value> = nb
            .caravans
            .iter()
            .map(|c| {
                json!({"id": c.id, "neighbour": c.neighbour, "day": c.day, "arrived": self.caravan_arrived.get(&c.id),
                    "trades": c.trades, "goods_left": c.goods.iter().map(|g| u64::from(g.count)).sum::<u64>(),
                    "offered": self.caravan_offered.get(&c.id),
                    "goods": c.goods.iter().map(|g| json!([g.kind.name(), g.count, g.quality])).collect::<Vec<_>>()})
            })
            .collect();
        let eurekas: Vec<Value> = (0..chronicle.len() as u32)
            .filter_map(|i| chronicle.entry(i))
            .filter(|e| e.kind == ChronicleKind::Eureka)
            .map(|e| json!({"tick": e.tick, "node": e.value, "artifact": e.cause}))
            .collect();
        let discoveries: Vec<Value> = (0..chronicle.len() as u32)
            .filter_map(|i| chronicle.entry(i))
            .filter(|e| e.kind == ChronicleKind::KnowledgeDiscovered)
            .map(|e| json!({"tick": e.tick, "node": e.value}))
            .collect();
        json!({
            "neighbours": {
                "list": nb.list.iter().map(neighbour_json).collect::<Vec<_>>(),
                "waves": waves, "caravans": caravans,
                "tallies": serde_json::to_value(nb.tallies).unwrap_or(Value::Null),
                "eurekas": eurekas, "discoveries": discoveries,
                "traded_in": res.colony.item_ledger.traded_in.iter().map(|(k, n)| (k.name().to_string(), json!(n))).collect::<serde_json::Map<String, Value>>(),
                "traded_out": res.colony.item_ledger.traded_out.iter().map(|(k, n)| (k.name().to_string(), json!(n))).collect::<serde_json::Map<String, Value>>(),
            },
            "flight": {"episodes": self.episodes, "moved_away": self.moved_away,
                "open_at_end": self.open.len()},
            "min_hp": self.min_hp,
            "apparel": {"wearers_day30": self.wearers_day30, "wearers_end": wearers(engine)},
            "wolf_deaths": self.wolf_deaths,
            "quarrels": quarrels,
            "quarrels_resolved": resolved,
            "overlap": overlap,
            "population": {"start": self.start_people, "end": people, "most": self.most_people,
                "fewest_after_day1": self.fewest_people},
        })
    }
}

fn neighbour_json(n: &sim_core::colony::neighbours::Neighbour) -> Value {
    let mut row = json!({"id": n.id, "edge": n.edge.name(), "distance_days": n.distance_days,
        "population": n.population, "attitude": n.attitude, "known": n.known.words()[0],
        "last_contact_day": n.last_contact_day});
    if n.known.upper() != [0, 0] {
        row["known_upper"] = json!(n.known.upper());
    }
    let high = n.known.words()[1];
    if high != 0 {
        row["known_high"] = json!(high);
    }
    row
}

#[cfg(test)]
mod c1_json_tests {
    use super::*;
    #[test]
    fn c1_probe_neighbour_mask_json_preserves_both_words() {
        use sim_core::colony::neighbours::{Edge, Neighbour};
        let mut neighbour = Neighbour {
            id: 0,
            name_key: 0,
            edge: Edge::from_code(0),
            distance_days: 1,
            population: 1,
            attitude: 50,
            known: u128::from(u64::MAX).into(),
            last_contact_day: None,
        };
        let low = neighbour_json(&neighbour);
        assert_eq!(low["known"].as_u64(), Some(u64::MAX));
        assert!(low.get("known_high").is_none());
        neighbour.known |=
            sim_core::colony::knowledge::bit(64) | sim_core::colony::knowledge::bit(127);
        let high = neighbour_json(&neighbour);
        assert_eq!(high["known"].as_u64(), Some(u64::MAX));
        assert_eq!(high["known_high"].as_u64(), Some((1_u64 << 63) | 1));
        assert!(high.get("known_upper").is_none());
        neighbour.known |=
            sim_core::colony::knowledge::bit(128) | sim_core::colony::knowledge::bit(255);
        let full = neighbour_json(&neighbour);
        assert_eq!(full["known_upper"], json!([1, 1_u64 << 63]));
    }
}
