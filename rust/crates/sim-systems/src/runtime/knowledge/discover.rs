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
//! within its distance of a hearth; CONTENT1 `MadeWithin(item, n, days)` holds when the village's
//! people made `n` of the item in the last `days` days (`ColonyState::made_by`), and only a person who
//! made one of them in that window may discover the node (discovery is a by-product of doing; curiosity
//! is not needed for it). Other candidates are adults whose novelty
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
            Cond::Stockpile(kind, _)
            | Cond::Made(kind, _)
            | Cond::MadeWithin(kind, _, _, _)
            | Cond::PracticedWithin(kind, _, _, _) => Some(*kind),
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

/// CONTENT1 (D-CONTENT1-16/20): items of `kind` made (and, when `practiced`, also used up as craft input)
/// in the last `days` days (today included) by person `who`, or by everyone (`None`), from
/// `ColonyState::made_by`.
pub fn made_within(
    res: &SimResources,
    who: Option<sim_core::components::AgentId>,
    kind: ItemKind,
    days: u16,
    practiced: bool,
) -> u64 {
    let today = sim_core::colony::knowledge::day_of(res.current_tick);
    let rows = |rows: &Vec<(u16, ItemKind, u32, u32)>| -> u64 {
        rows.iter()
            .filter(|(day, k, _, _)| *k == kind && today.saturating_sub(*day) < days)
            .map(|(_, _, made, used)| {
                u64::from(*made) + if practiced { u64::from(*used) } else { 0 }
            })
            .sum()
    };
    match who {
        Some(id) => res.colony.made_by.get(&id).map_or(0, rows),
        None => res.colony.made_by.values().map(rows).sum(),
    }
}

/// CONTENT1 (D-CONTENT1-20): the distinct days of the last `days` on which person `id` made (or, when
/// `practiced`, made or used) items of `kind`.
pub fn practice_days(
    res: &SimResources,
    id: sim_core::components::AgentId,
    kind: ItemKind,
    days: u16,
    practiced: bool,
) -> usize {
    let today = sim_core::colony::knowledge::day_of(res.current_tick);
    res.colony.made_by.get(&id).map_or(0, |rows| {
        rows.iter()
            .filter(|(day, k, made, used)| {
                *k == kind
                    && today.saturating_sub(*day) < days
                    && (*made > 0 || (practiced && *used > 0))
            })
            .map(|(day, _, _, _)| *day)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    })
}

/// CONTENT1 (D-CONTENT1-16/20): whether person `id` did the work a node's `MadeWithin` /
/// `PracticedWithin` conditions ask for — made (or worked with) each such item on at least `min_days`
/// distinct days of its window. `None` when the node has none.
pub fn did_the_work(
    res: &SimResources,
    id: sim_core::components::AgentId,
    node: &sim_core::colony::knowledge::KnowledgeDef,
) -> Option<bool> {
    let mut any = false;
    for c in &node.discover {
        let (kind, days, min_days, practiced) = match *c {
            Cond::MadeWithin(kind, _, days, min_days) => (kind, days, min_days, false),
            Cond::PracticedWithin(kind, _, days, min_days) => (kind, days, min_days, true),
            _ => continue,
        };
        any = true;
        if practice_days(res, id, kind, days, practiced) < usize::from(min_days.max(1)) {
            return Some(false);
        }
    }
    any.then_some(true)
}

use sim_core::colony::practice::{Evidence, EvidenceId};

fn matches_evidence(
    node: &sim_core::colony::knowledge::KnowledgeDef,
    event: &Evidence,
    today: u16,
) -> bool {
    let age = today.saturating_sub(sim_core::colony::knowledge::day_of(event.tick));
    node.discover.iter().any(|c| match *c {
        Cond::MadeWithin(kind, _, days, _) => age < days && event.kinds.contains(&(kind, true)),
        Cond::PracticedWithin(kind, _, days, _) => {
            age < days && event.kinds.iter().any(|(item, _)| *item == kind)
        }
        _ => false,
    })
}

/// CONTENT1 (D-CONTENT1-21): discovery as a by-product of doing. Called by the job layer after person `id`'s step
/// recorded the work as `evidence`: for every Connected node with a MadeWithin /
/// PracticedWithin condition on one of those items that the adult does not practise, whose prerequisites they practise,
/// whose settlement conditions hold and whose practice they did ([`did_the_work`]), one keyed draw
/// (`STREAM_KNOWLEDGE`, slot 0x2_1000 + node id) wins with one chance in `practice_event_odds[difficulty - 1]`.
pub fn practice_draws(
    world: &mut World,
    res: &mut SimResources,
    entity: hecs::Entity,
    id: sim_core::components::AgentId,
    evidence: EvidenceId,
) {
    let Some(rule) = rule(res) else {
        return;
    };
    if world.get::<&sim_core::components::Child>(entity).is_ok() {
        return;
    }
    let key = world
        .get::<&sim_core::components::Lineage>(entity)
        .map_or(id, |l| l.key);
    let tick = res.current_tick;
    let d = defs();
    let mut k = knowledge_of(world, entity);
    let mut found = Vec::new();
    for node in &d.nodes {
        if node.status != sim_core::colony::knowledge::ContentStatus::Connected
            || k.practises(node.id)
            || !node.prereqs.iter().all(|r| k.practises(*r))
        {
            continue;
        }
        let today = sim_core::colony::knowledge::day_of(tick);
        if !res
            .colony
            .practice_evidence
            .event(id, evidence)
            .is_some_and(|event| matches_evidence(node, event, today))
            || did_the_work(res, id, node) != Some(true)
            || !node.discover.iter().all(|c| holds(world, res, *c))
            || !res.colony.practice_evidence.claim(id, node.id, evidence)
        {
            continue;
        }
        let odds =
            u64::from(d.practice_event_odds[usize::from(node.difficulty.clamp(1, 3) - 1)].max(1));
        let draw = keyed_below(
            res.world_seed,
            STREAM_KNOWLEDGE,
            key,
            tick,
            0x2_1000 + u32::from(node.id),
            0,
            odds,
        );
        if draw == 0 {
            let source = k
                .get(node.id)
                .map_or(Source::Discovered, |entry| entry.source());
            let entry = k.acquisition_proficiency(node.id, rule.discovery_gain, source);
            k.raise_to(node.id, entry, Source::Discovered, tick);
            found.push(node.id);
        }
    }
    if found.is_empty() {
        return;
    }
    store(world, entity, k);
    crate::runtime::mood::note(world, res, entity, crate::runtime::mood::Fact::Discovered);
    for node in found {
        res.colony.tallies.discoveries += 1;
        let cause = discovery_cause(&res.chronicle, node);
        res.chronicle.push_caused(
            ChronicleEntry::new(tick, ChronicleKind::KnowledgeDiscovered)
                .subject(id)
                .value(i64::from(node)),
            cause.map(sim_core::chronicle::CauseRef::Entry),
        );
    }
}

/// CONTENT1 (D-CONTENT1-22): see the call in [`DiscoverySystem`]'s tick.
fn catch_up_draws(world: &mut World, res: &mut SimResources, adults: &[super::Person]) {
    let Some(rule) = rule(res) else {
        return;
    };
    let d = defs();
    let tick = res.current_tick;
    let today = sim_core::colony::knowledge::day_of(tick);
    for p in adults {
        let mut k = knowledge_of(world, p.entity);
        let mut found = Vec::new();
        for node in &d.nodes {
            if node.status != sim_core::colony::knowledge::ContentStatus::Connected
                || k.practises(node.id)
                || !node.prereqs.iter().all(|r| k.practises(*r))
                || did_the_work(res, p.id, node) != Some(true)
                || !node.discover.iter().all(|c| holds(world, res, *c))
            {
                continue;
            }
            let events: Vec<_> = res
                .colony
                .practice_evidence
                .events(p.id)
                .iter()
                .filter(|event| matches_evidence(node, event, today))
                .map(|event| event.id)
                .collect();
            let odds = u64::from(
                d.practice_event_odds[usize::from(node.difficulty.clamp(1, 3) - 1)].max(1),
            );
            let won = events.into_iter().enumerate().any(|(i, evidence)| {
                if !res.colony.practice_evidence.claim(p.id, node.id, evidence) {
                    return false;
                }
                let draw = keyed_below(
                    res.world_seed,
                    STREAM_KNOWLEDGE,
                    p.key,
                    tick,
                    0x3_0000
                        + (u32::from(node.id) << 8)
                        + u32::try_from(i % 256).unwrap_or_default(),
                    u32::try_from(i / 256).unwrap_or(u32::MAX),
                    odds,
                );
                draw == 0
            });
            if won {
                let source = k
                    .get(node.id)
                    .map_or(Source::Discovered, |entry| entry.source());
                let entry = k.acquisition_proficiency(node.id, rule.discovery_gain, source);
                k.raise_to(node.id, entry, Source::Discovered, tick);
                found.push(node.id);
            }
        }
        if found.is_empty() {
            continue;
        }
        store(world, p.entity, k);
        crate::runtime::mood::note(world, res, p.entity, crate::runtime::mood::Fact::Discovered);
        for node in found {
            res.colony.tallies.discoveries += 1;
            let cause = discovery_cause(&res.chronicle, node);
            res.chronicle.push_caused(
                ChronicleEntry::new(tick, ChronicleKind::KnowledgeDiscovered)
                    .subject(p.id)
                    .value(i64::from(node)),
                cause.map(sim_core::chronicle::CauseRef::Entry),
            );
        }
    }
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
        Cond::MadeWithin(kind, n, days, _) => {
            made_within(res, None, kind, days, false) >= u64::from(n)
        }
        Cond::PracticedWithin(kind, n, days, _) => {
            made_within(res, None, kind, days, true) >= u64::from(n)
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
                    (clues & bit(n.id) != 0
                        && matches!(
                            c,
                            Cond::Stockpile(..)
                                | Cond::Made(..)
                                | Cond::MadeWithin(..)
                                | Cond::PracticedWithin(..)
                        ))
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
        let everyone = people(world, resources);
        // CONTENT1: the dead made nothing more; their records go.
        let alive: std::collections::BTreeSet<u64> = everyone.iter().map(|p| p.id).collect();
        resources.colony.made_by.retain(|id, _| alive.contains(id));
        resources.colony.practice_evidence.retain_recent(
            &alive,
            sim_core::colony::knowledge::day_of(tick),
            crate::runtime::jobs::execute::MADE_KEEP_DAYS,
        );
        let adults: Vec<_> = everyone.into_iter().filter(|p| p.adult).collect();
        // D-22: retry eligibility for recent work whose draw has not been consumed.
        catch_up_draws(world, resources, &adults);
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
        // CONTENT1 (D-CONTENT1-16): a node with `MadeWithin` conditions is found by the people who did
        // that work lately (curious or not); other nodes by the curious, as before.
        let is_curious = |p: &super::Person| p.ns >= rule.discovery_ns || curious.contains(&p.id);
        let candidates = adults;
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
                // CONTENT1 (D-CONTENT1-21): practice nodes are found at practice events (practice_draws); the
                // time-based draw reaches them only through a clue (M5.5 eureka), for the curious.
                let eligible = match did_the_work(resources, p.id, node) {
                    Some(_) => clue_mask & bit(node.id) != 0 && is_curious(&p),
                    None => is_curious(&p),
                };
                if !eligible {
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
                    let source = k
                        .get(node.id)
                        .map_or(Source::Discovered, |entry| entry.source());
                    let entry = k.acquisition_proficiency(node.id, rule.discovery_gain, source);
                    k.raise_to(node.id, entry, Source::Discovered, tick);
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

/// FRAME1 F3: the god's "Omen" (a revelation): the first adult (by id) who practises every prerequisite of a wired
/// node that nobody practises yet learns the lowest such node; logged as an ordinary `KnowledgeDiscovered`.
pub fn revelation(world: &mut World, res: &mut SimResources) -> Option<u8> {
    let rule = rule(res)?;
    let d = defs();
    let tick = res.current_tick;
    let mut adults: Vec<(sim_core::components::AgentId, hecs::Entity, Knowledge)> = world
        .query::<&sim_core::components::Agent>()
        .without::<&sim_core::components::Child>()
        .iter()
        .map(|(e, a)| (a.id, e, knowledge_of(world, e)))
        .collect();
    adults.sort_by_key(|a| a.0);
    let anyone = |node: u8| adults.iter().any(|(_, _, k)| k.practises(node));
    let (id, entity, node) = adults.iter().find_map(|(id, entity, k)| {
        d.nodes
            .iter()
            .find(|n| {
                n.status == sim_core::colony::knowledge::ContentStatus::Connected
                    && !anyone(n.id)
                    && n.prereqs.iter().all(|r| k.practises(*r))
            })
            .map(|n| (*id, *entity, n.id))
    })?;
    let mut k = knowledge_of(world, entity);
    let entry = k.acquisition_proficiency(node, rule.discovery_gain, Source::Discovered);
    k.raise_to(node, entry, Source::Discovered, tick);
    store(world, entity, k);
    res.colony.tallies.discoveries += 1;
    res.chronicle.push(
        ChronicleEntry::new(tick, ChronicleKind::KnowledgeDiscovered)
            .subject(id)
            .value(i64::from(node)),
    );
    Some(node)
}

/// FRAME1 F5: reveal one named node to the first adult (by id) when nobody practises it yet, as an era's
/// new craft; the same acquisition and chronicle entry as a discovery. Returns whether it was revealed.
pub fn reveal(world: &mut World, res: &mut SimResources, name: &str) -> bool {
    let Some(rule) = rule(res) else {
        return false;
    };
    let Some(node) = sim_core::colony::knowledge::id(name) else {
        return false;
    };
    let mut adults: Vec<(sim_core::components::AgentId, hecs::Entity)> = world
        .query::<&sim_core::components::Agent>()
        .without::<&sim_core::components::Child>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect();
    adults.sort_by_key(|a| a.0);
    if adults
        .iter()
        .any(|(_, e)| knowledge_of(world, *e).practises(node))
    {
        return false;
    }
    let Some(&(id, entity)) = adults.first() else {
        return false;
    };
    let tick = res.current_tick;
    let mut k = knowledge_of(world, entity);
    let entry = k.acquisition_proficiency(node, rule.discovery_gain, Source::Discovered);
    k.raise_to(node, entry, Source::Discovered, tick);
    store(world, entity, k);
    res.colony.tallies.discoveries += 1;
    res.chronicle.push(
        ChronicleEntry::new(tick, ChronicleKind::KnowledgeDiscovered)
            .subject(id)
            .value(i64::from(node)),
    );
    true
}

#[cfg(test)]
mod made_within_tests {
    use sim_core::colony::knowledge::{defs, id, DAY_TICKS};
    use sim_core::colony::ItemKind;

    /// D-CONTENT1-16: `MadeWithin` counts only what was made in the window, and only a person who
    /// made it may discover the node.
    #[test]
    fn made_within_is_a_recent_window_and_names_the_makers() {
        let mut res = sim_engine::SimResources::new(4, 4, sim_core::MaterialRegistry::new());
        let pot = ItemKind::from_name("raw_pot").expect("raw pot");
        // Person 1 formed pots on two days (2 + 1); person 3 once (one batch of 3).
        res.colony
            .made_by
            .insert(1, vec![(1, pot, 2, 0), (2, pot, 1, 0)]);
        res.colony.made_by.insert(3, vec![(2, pot, 3, 0)]);
        res.current_tick = 5 * DAY_TICKS;
        assert_eq!(super::made_within(&res, None, pot, 8, false), 6);
        assert_eq!(super::made_within(&res, Some(2), pot, 8, false), 0);
        let firing = defs()
            .get(id("pot_firing").expect("pot firing"))
            .expect("def");
        assert_eq!(super::did_the_work(&res, 1, firing), Some(true));
        assert_eq!(super::did_the_work(&res, 2, firing), Some(false));
        // D-CONTENT1-21: min_days is back to 1, so one batch inside the window is practice.
        assert_eq!(super::did_the_work(&res, 3, firing), Some(true));
        // Day 10: the pots of day 2 are older than the 8-day window.
        res.current_tick = 10 * DAY_TICKS;
        assert_eq!(super::made_within(&res, None, pot, 8, false), 0);
        let hafting = defs().get(id("hafting").expect("hafting")).expect("def");
        assert_eq!(super::did_the_work(&res, 2, hafting), None);
    }
    /// D-CONTENT1-17 §2 b-d / D-21: practice nodes are found at practice events, and only by people who made the item
    /// inside the window (here spinning: flax stalks, 8 days); the same flax 10 or 30 days later qualifies no one, and the
    /// time-based check never finds them.
    #[test]
    fn only_recent_makers_discover_a_made_within_node() {
        use sim_core::chronicle::ChronicleKind;
        use sim_core::colony::knowledge::{Knowledge, Source};
        use sim_core::components::{Agent, Position};
        use sim_engine::RuntimeSystem;
        let spinning = id("spinning").expect("spinning");
        let cultivation = id("cultivation").expect("cultivation");
        let flax = ItemKind::from_name("flax_stalks").expect("flax");
        let run = |from_day: u64| -> Vec<u64> {
            let mut world = hecs::World::new();
            let mut people = Vec::new();
            for who in 1..=12u64 {
                let mut k = Knowledge::default();
                k.set(cultivation, 500, Source::Seeded, 0);
                people.push((
                    who,
                    world.spawn((Agent { id: who }, Position::new(1, 1), k)),
                ));
            }
            let mut res = sim_engine::SimResources::new(4, 4, sim_core::MaterialRegistry::new());
            res.rules = sim_core::rules::WorldRules::colony(0);
            // People 1-8 gathered flax stalks on days 0 and 1; 9-12 did not.
            for who in 1..=8u64 {
                res.colony
                    .made_by
                    .insert(who, vec![(0, flax, 1, 0), (1, flax, 1, 0)]);
            }
            let mut system = super::DiscoverySystem;
            for step in 0..48 {
                res.current_tick = from_day * DAY_TICKS + step * 240;
                // The time-based check alone never finds a practice node.
                system.tick(&mut world, &mut res);
                // Everyone handles flax at this step; only the recent makers are eligible.
                for &(who, entity) in &people {
                    let evidence = res.colony.practice_evidence.record(
                        who,
                        res.current_tick,
                        vec![(flax, true)],
                    );
                    super::practice_draws(&mut world, &mut res, entity, who, evidence);
                }
            }
            res.chronicle
                .entries()
                .iter()
                .filter(|e| {
                    e.kind == ChronicleKind::KnowledgeDiscovered && e.value == i64::from(spinning)
                })
                .filter_map(|e| e.subject)
                .collect()
        };
        let recent = run(0);
        assert!(!recent.is_empty(), "makers discover inside the window");
        assert!(recent.iter().all(|who| (1..=8).contains(who)), "{recent:?}");
        assert!(
            run(10).is_empty(),
            "one old batch never re-qualifies anyone"
        );
        assert!(run(30).is_empty(), "no discovery 30 days after the making");
    }
}
