//! DiscoverySystem: curious adults who hold every prerequisite may discover a node whose settlement conditions hold.
//!
//! Priority: 163 (`DISCOVERY_PRIORITY`). Interval: 240 ticks (fixed; `KnowledgeRule::discovery_interval` must match — a test checks). Gate: `ColonyRule::knowledge`.
//! Reads: `Agent`, `Child`, `Lineage`, `Temperament`, `Knowledge`, `Skills`; `SimResources.colony` (ground items, zones, resource nodes, item ledger, story pressures), `ore` (revealed deposits), `settlements` (hearths), `rules` (neighbours: eureka), `world_seed`
//! Writes: `Knowledge` (a discovered node at `discovery_gain` ‰, `Source::Discovered`); `SimResources.colony.tallies` (discoveries), `colony.neighbours.tallies` (eurekas), `chronicle`
//! Events: chronicle `KnowledgeDiscovered` (subject the discoverer, value the node id), M5.5 `Eureka` (cause the artifact, value the node)
//!
//! M4 goal 3.3 (ADR 0025). Each check first evaluates every node's discovery
//! conditions once for the settlement ([`conditions`]): stockpile counts are
//! the items on stockpile cells, skill and knowledge conditions hold when any
//! living person meets them, a clay-bank condition when a clay bank lies
//! within its distance of a hearth. Candidates are adults whose novelty
//! seeking is at least `discovery_ns` or who are among the most curious
//! `discovery_top_permille` of adults (at least one; DECISIONS D19), in
//! `AgentId` order; for each node in id
//! order that has conditions, all of them true, which the candidate does not
//! practise, and whose prerequisites the candidate all practises, one keyed
//! draw (`STREAM_KNOWLEDGE`, subject = the lineage key, slot 0x2_0000 + id)
//! succeeds with odds 1 in `discovery_odds[difficulty − 1]`.
//!
//! M5.5 (ADR 0032, eureka; only under `ColonyRule::neighbours`): while the
//! colony holds an artifact whose producing node no living colonist practises
//! (`neighbours::trade::clues`), that node's stockpile/made conditions count as met
//! and its draw succeeds on `eureka_permille` / 1,000 of the odds (×3) — the
//! same keyed draw, so a clue only widens it. A discovery the clue decided (the
//! plain draw would have lost, or the node's conditions were met only through
//! the clue) is also chronicled `Eureka` (the artifact and the node) and
//! counted in `neighbours.tallies.eurekas`.
use hecs::World;
use sim_core::chronicle::{ChronicleEntry, ChronicleKind};
use sim_core::colony::knowledge::KnowledgeMask;
use sim_core::colony::knowledge::{bit, defs, Cond, Knowledge, Source};
use sim_core::colony::{ItemKind, NodeKind, Skills};
use sim_core::rng::{keyed_below, STREAM_KNOWLEDGE};
use sim_engine::{RuntimeSystem, SimResources};

use super::{knowledge_of, people, rule, store};

/// Priority of [`DiscoverySystem`].
pub const DISCOVERY_PRIORITY: u32 = 163;

/// See the module header.
#[derive(Debug, Default)]
pub struct DiscoverySystem;

/// Items of `kind` lying on stockpile cells (reserved or not).
pub fn stockpiled(res: &SimResources, kind: ItemKind) -> u32 {
    let c = &res.colony;
    c.ground_items
        .iter()
        .filter(|(t, s)| s.kind == kind && c.zone_of_tile.contains_key(t))
        .map(|(_, s)| u32::from(s.count))
        .sum()
}

/// Whether a clay bank lies within `d` (Chebyshev) of a hearth.
pub fn clay_bank_near(res: &SimResources, d: u32) -> bool {
    let hearths = crate::runtime::jobs::hearth::hearth_tiles(res);
    res.colony.nodes.iter().any(|(t, n)| {
        n.kind == NodeKind::ClayBank
            && hearths
                .iter()
                .any(|h| crate::runtime::jobs::items::chebyshev(*h, *t) <= d)
    })
}

/// CONTENT1: the chronicle entry a discovery of `id` grew from — the latest trade for a trade
/// condition, else the latest discovery of a prerequisite or known-condition node, else the
/// settlement's founding (the founders brought the prerequisites).
pub fn discovery_cause(chronicle: &sim_core::chronicle::Chronicle, id: u8) -> Option<u32> {
    let node = defs().get(id)?;
    if node.discover.iter().any(|c| matches!(c, Cond::Trades(_))) {
        if let Some(i) = chronicle.last_index_where(|e| e.kind == ChronicleKind::Traded) {
            return Some(i);
        }
    }
    // Perceived causes: the ore someone saw, the pressure the village endured.
    if node.discover.iter().any(|c| matches!(c, Cond::OreSeen(_))) {
        if let Some(i) = chronicle.last_index_where(|e| e.kind == ChronicleKind::OreDiscovered) {
            return Some(i);
        }
    }
    for c in &node.discover {
        if let Cond::Endured(kind, _) = c {
            if let Some(i) = chronicle.last_index_where(|e| {
                e.kind == ChronicleKind::PressureBegan && e.cause == kind.code()
            }) {
                return Some(i);
            }
        }
    }
    // The latest steward order that gathered or made a material of a stockpile/made condition, for its
    // perceived need (the rule's label: cold, binding, grain on hand).
    let materials: Vec<sim_core::colony::ItemKind> = node
        .discover
        .iter()
        .filter_map(|c| match c {
            Cond::Stockpile(kind, _) | Cond::Made(kind, _) => Some(*kind),
            _ => None,
        })
        .collect();
    if let Ok(data) = sim_core::colony::steward::rules() {
        let serving: Vec<u32> = data
            .rules
            .iter()
            .filter(|rule| match &rule.action {
                sim_core::colony::steward::Action::Gather { items } => {
                    items.iter().any(|(kind, _)| materials.contains(kind))
                }
                sim_core::colony::steward::Action::Bills { recipes, .. } => {
                    recipes.iter().any(|(recipe, _)| {
                        recipe
                            .recipe()
                            .is_some_and(|r| materials.contains(&r.output.0))
                    })
                }
                _ => false,
            })
            .map(|rule| u32::from(rule.id))
            .collect();
        if !serving.is_empty() {
            if let Some(i) = chronicle.last_index_where(|e| {
                e.kind == ChronicleKind::StewardAction && serving.contains(&e.cause)
            }) {
                return Some(i);
            }
        }
    }
    let roots: Vec<i64> = node
        .prereqs
        .iter()
        .copied()
        .chain(node.discover.iter().filter_map(|c| match c {
            Cond::Knows(other, _) => Some(*other),
            _ => None,
        }))
        .map(i64::from)
        .collect();
    chronicle
        .last_index_where(|e| {
            matches!(
                e.kind,
                ChronicleKind::KnowledgeDiscovered | ChronicleKind::Eureka
            ) && roots.contains(&e.value)
        })
        .or_else(|| {
            chronicle
                .entries()
                .iter()
                .position(|e| e.kind == ChronicleKind::SettlementFormed)
                .and_then(|i| u32::try_from(i).ok())
        })
}

/// Whether one condition holds for the settlement.
pub fn holds(world: &World, res: &SimResources, cond: Cond) -> bool {
    match cond {
        Cond::Stockpile(kind, n) => stockpiled(res, kind) >= u32::from(n),
        Cond::Skill(skill, level) => world
            .query::<&Skills>()
            .iter()
            .any(|(_, s)| s.level(skill) >= level),
        Cond::Knows(id, p) => world
            .query::<&Knowledge>()
            .iter()
            .any(|(_, k)| k.proficiency(id) >= p),
        Cond::ClayBankNear(d) => clay_bank_near(res, d),
        Cond::Trades(count) => res.colony.neighbours.tallies.trades >= u64::from(count),
        Cond::OreSeen(n) => {
            res.ore.deposits.values().filter(|d| d.revealed).count() >= usize::from(n)
        }
        Cond::Endured(kind, n) => {
            let story = &res.colony.story;
            story
                .history
                .iter()
                .chain(&story.active)
                .filter(|p| p.kind == kind)
                .count()
                >= usize::from(n)
        }
        Cond::Made(kind, n) => {
            res.colony
                .item_ledger
                .created
                .get(&kind)
                .copied()
                .unwrap_or(0)
                >= u64::from(n)
        }
        Cond::Practice(code, count) => world.query::<&Skills>().iter().any(|(_, skills)| {
            skills
                .completed
                .get(usize::from(code))
                .is_some_and(|done| *done >= count)
        }),
    }
}

/// The nodes whose discovery conditions all hold now (bit `i` = node `i`;
/// a node without conditions is never set: it is not discovered).
pub fn conditions(world: &World, res: &SimResources) -> KnowledgeMask {
    conditions_with(world, res, KnowledgeMask::ZERO)
}

/// [`conditions`] where the nodes of `clues` (M5.5 eureka) count their stockpile/made conditions as met.
pub fn conditions_with(world: &World, res: &SimResources, clues: KnowledgeMask) -> KnowledgeMask {
    defs()
        .nodes
        .iter()
        .filter(|n| {
            n.status == sim_core::colony::knowledge::ContentStatus::Connected
                && !n.discover.is_empty()
                && n.discover.iter().all(|c| {
                    (clues & bit(n.id) != 0 && matches!(c, Cond::Stockpile(..) | Cond::Made(..)))
                        || holds(world, res, *c)
                })
        })
        .fold(KnowledgeMask::ZERO, |m, n| m | bit(n.id))
}

impl RuntimeSystem for DiscoverySystem {
    fn name(&self) -> &str {
        "DiscoverySystem"
    }

    fn priority(&self) -> u32 {
        DISCOVERY_PRIORITY
    }

    fn tick_interval(&self) -> u64 {
        240
    }

    fn tick(&mut self, world: &mut World, resources: &mut SimResources) {
        let Some(rule) = rule(resources) else {
            return;
        };
        let tick = resources.current_tick;
        let seed = resources.world_seed;
        let adults: Vec<_> = people(world, resources)
            .into_iter()
            .filter(|p| p.adult)
            .collect();
        // The top share by novelty seeking (ties by AgentId), at least one.
        let mut ranked: Vec<(std::cmp::Reverse<u16>, u64)> = adults
            .iter()
            .map(|p| (std::cmp::Reverse(p.ns), p.id))
            .collect();
        ranked.sort_unstable();
        let top = (adults.len() as u64 * u64::from(rule.discovery_top_permille))
            .div_ceil(1000)
            .max(1) as usize;
        let curious: std::collections::BTreeSet<u64> =
            ranked.iter().take(top).map(|r| r.1).collect();
        let candidates: Vec<_> = adults
            .into_iter()
            .filter(|p| p.ns >= rule.discovery_ns || curious.contains(&p.id))
            .collect();
        if candidates.is_empty() {
            return;
        }
        // M5.5 (ADR 0032): artifacts that hint at a node no one practises — only under the neighbour rule (review F2).
        let neighbours = crate::runtime::neighbours::rule(resources);
        let clues = if neighbours.is_some() {
            crate::runtime::neighbours::trade::clues(world, resources)
        } else {
            std::collections::BTreeMap::new()
        };
        let clue_mask = clues.keys().fold(KnowledgeMask::ZERO, |m, id| m | bit(*id));
        let eureka = neighbours.map_or(1000, |r| r.eureka_permille);
        let open = conditions_with(world, resources, clue_mask);
        if open == 0 {
            return;
        }
        // The nodes open without the clues: a clue node's discovery is a eureka only when the clue decided it.
        let plain = if clue_mask == 0 {
            open
        } else {
            conditions_with(world, resources, KnowledgeMask::ZERO)
        };
        let d = defs();
        for p in candidates {
            let mut k = knowledge_of(world, p.entity);
            let mut found = Vec::new();
            for node in d.nodes.iter().filter(|n| open & bit(n.id) != 0) {
                if k.practises(node.id) || !node.prereqs.iter().all(|r| k.practises(*r)) {
                    continue;
                }
                let odds = rule.discovery_odds[usize::from(node.difficulty.clamp(1, 3) - 1)].max(1);
                // One in `odds`, or (a clue) `eureka` ‰ of one in `odds`: wins below `wins` of `odds × 1,000`.
                let clue = clue_mask & bit(node.id) != 0;
                let wins = if clue { u64::from(eureka) } else { 1000 };
                let draw = keyed_below(
                    seed,
                    STREAM_KNOWLEDGE,
                    p.key,
                    tick,
                    0x2_0000 + u32::from(node.id),
                    0,
                    u64::from(odds),
                );
                if draw * 1000 < wins {
                    k.raise_to(node.id, rule.discovery_gain, Source::Discovered, tick);
                    // Without the clue it would have needed both its conditions and the plain draw (review F5).
                    let decided = clue && (draw > 0 || plain & bit(node.id) == 0);
                    found.push((node.id, decided));
                }
            }
            if found.is_empty() {
                continue;
            }
            store(world, p.entity, k);
            // M5 (ADR 0030): a discovery cheers for days.
            crate::runtime::mood::note(
                world,
                resources,
                p.entity,
                crate::runtime::mood::Fact::Discovered,
            );
            for (id, clue) in found {
                resources.colony.tallies.discoveries += 1;
                let cause = discovery_cause(&resources.chronicle, id);
                resources.chronicle.push_caused(
                    ChronicleEntry::new(tick, ChronicleKind::KnowledgeDiscovered)
                        .subject(p.id)
                        .value(i64::from(id)),
                    cause.map(sim_core::chronicle::CauseRef::Entry),
                );
                if let Some(artifact) = clues.get(&id).filter(|_| clue) {
                    resources.colony.neighbours.tallies.eurekas += 1;
                    resources.chronicle.push(
                        ChronicleEntry::new(tick, ChronicleKind::Eureka)
                            .subject(p.id)
                            .cause(artifact.code())
                            .value(i64::from(id)),
                    );
                }
            }
        }
    }
}
