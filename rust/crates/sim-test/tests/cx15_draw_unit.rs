//! Regression fixtures for the CONTENT1 practice draw contract.

use hecs::Entity;
use sim_core::colony::knowledge::{id, Knowledge, Source, DAY_TICKS};
use sim_core::colony::{practice::EvidenceId, ItemKind};
use sim_core::components::{Agent, Child};
use sim_core::rng::{keyed_below, STREAM_KNOWLEDGE};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::runtime::knowledge::{
    decay::KnowledgeDecaySystem,
    discover::{practice_draws, DiscoverySystem},
};

fn mark(case: &str, stage: &str) {
    eprintln!("CX15 CASE {case} {stage}");
}

fn fixture() -> (SimEngine, u64, Entity, ItemKind) {
    let mut engine = sim_test::colony_engine(0);
    let (actor, entity, key) = engine
        .world
        .query::<(&Agent, Option<&sim_core::components::Lineage>)>()
        .without::<&Child>()
        .iter()
        .map(|(entity, (agent, lineage))| (agent.id, entity, lineage.map_or(agent.id, |l| l.key)))
        .min_by_key(|row| row.0)
        .expect("adult");
    engine.resources.current_tick = (DAY_TICKS..DAY_TICKS + 240)
        .find(|tick| {
            keyed_below(
                engine.resources.world_seed,
                STREAM_KNOWLEDGE,
                key,
                *tick,
                0x2_1000 + u32::from(id("pot_firing").expect("tech")),
                0,
                6,
            ) != 0
                && keyed_below(
                    engine.resources.world_seed,
                    STREAM_KNOWLEDGE,
                    key,
                    *tick,
                    0x3_0000 + (u32::from(id("pot_firing").expect("tech")) << 8),
                    0,
                    6,
                ) != 0
        })
        .expect("a deterministic miss");
    let pot = ItemKind::from_name("raw_pot").expect("raw pot");
    engine
        .resources
        .colony
        .made_by
        .insert(actor, vec![(1, pot, 2, 0)]);
    grant(&mut engine, entity, "fire_keeping");
    (engine, actor, entity, pot)
}

fn grant(engine: &mut SimEngine, entity: Entity, name: &str) {
    engine
        .world
        .get::<&mut Knowledge>(entity)
        .expect("knowledge")
        .set(
            id(name).expect("tech"),
            650,
            Source::Seeded,
            engine.resources.current_tick,
        );
}

fn record(engine: &mut SimEngine, actor: u64, item: ItemKind) -> EvidenceId {
    engine.resources.colony.practice_evidence.record(
        actor,
        engine.resources.current_tick,
        vec![(item, true)],
    )
}

fn practice(engine: &mut SimEngine, entity: Entity, actor: u64, evidence: EvidenceId) {
    practice_draws(
        &mut engine.world,
        &mut engine.resources,
        entity,
        actor,
        evidence,
    );
}

fn processed(engine: &SimEngine, actor: u64, name: &str, evidence: EvidenceId) -> bool {
    engine
        .resources
        .colony
        .practice_evidence
        .processed(actor, id(name).expect("tech"), evidence)
}

fn scan(engine: &mut SimEngine) {
    DiscoverySystem.tick(&mut engine.world, &mut engine.resources);
}

#[test]
fn cx15_draw_cases() {
    let (mut engine, actor, entity, pot) = fixture();
    let evidence = record(&mut engine, actor, pot);
    mark("a", "start");
    practice(&mut engine, entity, actor, evidence);
    scan(&mut engine);
    assert!(!processed(&engine, actor, "pot_firing", evidence), "a");
    mark("b", "start");
    grant(&mut engine, entity, "pot_forming");
    let rows = engine
        .resources
        .colony
        .made_by
        .remove(&actor)
        .expect("practice totals");
    scan(&mut engine);
    assert!(
        !processed(&engine, actor, "pot_firing", evidence),
        "b: missing work"
    );
    engine
        .resources
        .colony
        .made_by
        .insert(actor, vec![(1, pot, 1, 0)]);
    scan(&mut engine);
    assert!(
        !processed(&engine, actor, "pot_firing", evidence),
        "b: settlement quantity too low"
    );
    engine.resources.colony.made_by.insert(actor, rows);
    scan(&mut engine);
    assert!(processed(&engine, actor, "pot_firing", evidence), "b");
    mark("c", "prerequisite_redelivery");
    scan(&mut engine);

    let (mut engine, actor, entity, pot) = fixture();
    grant(&mut engine, entity, "pot_forming");
    let evidence = record(&mut engine, actor, pot);
    mark("c", "first_callback");
    practice(&mut engine, entity, actor, evidence);
    assert!(
        processed(&engine, actor, "pot_firing", evidence),
        "c: first draw"
    );
    let before = engine.resources.colony.tallies.discoveries;
    let tech = id("pot_firing").expect("tech");
    let key = engine
        .world
        .get::<&sim_core::components::Lineage>(entity)
        .map_or(actor, |l| l.key);
    let next = engine.resources.current_tick + 1;
    engine.resources.current_tick = (next..next + 240)
        .find(|tick| {
            keyed_below(
                engine.resources.world_seed,
                STREAM_KNOWLEDGE,
                key,
                *tick,
                0x2_1000 + u32::from(tech),
                0,
                6,
            ) == 0
        })
        .expect("winning replay tick");
    mark("c", "callback_redelivery");
    practice(&mut engine, entity, actor, evidence);
    let next = engine.resources.current_tick + 1;
    engine.resources.current_tick = (next..next + 240)
        .find(|tick| {
            keyed_below(
                engine.resources.world_seed,
                STREAM_KNOWLEDGE,
                key,
                *tick,
                0x3_0000 + (u32::from(tech) << 8),
                0,
                6,
            ) == 0
        })
        .expect("winning catch-up tick");
    mark("c", "cross_trigger");
    scan(&mut engine);
    assert_eq!(engine.resources.colony.tallies.discoveries, before, "c");
    assert!(!engine.resources.colony.practice_evidence.claim(
        actor,
        id("pot_firing").expect("tech"),
        evidence
    ));
    mark("f", "save_reload");
    let tick = engine.resources.current_tick;
    let bytes = sim_systems::save::save(&mut engine).expect("save");
    let mut loaded = sim_systems::save::load(&bytes).expect("load");
    let loaded_entity = loaded
        .world
        .query::<&Agent>()
        .iter()
        .find(|(_, a)| a.id == actor)
        .expect("loaded actor")
        .0;
    assert_eq!(loaded.resources.current_tick, tick);
    assert!(processed(&loaded, actor, "pot_firing", evidence), "f");
    practice(&mut loaded, loaded_entity, actor, evidence);
    mark("f", "prerequisite_rescan");
    scan(&mut loaded);
    assert_eq!(loaded.resources.colony.tallies.discoveries, before, "f");
    let (mut engine, actor, entity, pot) = fixture();
    grant(&mut engine, entity, "pot_forming");
    grant(&mut engine, entity, "pot_firing");
    let evidence = record(&mut engine, actor, pot);
    mark("e", "already_held");
    practice(&mut engine, entity, actor, evidence);
    scan(&mut engine);

    assert!(!processed(&engine, actor, "pot_firing", evidence), "e");

    let (mut engine, actor, entity, _) = fixture();
    for name in ["stone_grinding", "cultivation", "packed_floor"] {
        grant(&mut engine, entity, name);
    }
    let grain = ItemKind::from_name("wild_grain").expect("grain");
    engine
        .resources
        .colony
        .made_by
        .insert(actor, vec![(1, grain, 24, 0)]);
    {
        engine
            .world
            .insert_one(entity, sim_core::colony::Skills::default())
            .expect("seed skill fixture");
        let mut skills = engine
            .world
            .get::<&mut sim_core::colony::Skills>(entity)
            .expect("skills");
        skills.complete(sim_core::colony::JobKind::Craft {
            workshop: 1,
            bill: 1,
            at: (0, 0),
        });
        skills.complete(sim_core::colony::JobKind::Craft {
            workshop: 1,
            bill: 1,
            at: (0, 0),
        });
        for _ in 0..3 {
            skills.complete(sim_core::colony::JobKind::Build { site: (0, 0) });
        }
    }
    mark("d", "shared_evidence");
    let grain = record(&mut engine, actor, grain);
    practice(&mut engine, entity, actor, grain);
    assert!(processed(&engine, actor, "querns", grain), "d: querns");
    assert!(processed(&engine, actor, "granary", grain), "d: granary");

    let (mut engine, actor, entity, pot) = fixture();
    grant(&mut engine, entity, "pot_forming");
    let tech = id("pot_firing").expect("pot firing");
    let key = engine
        .world
        .get::<&sim_core::components::Lineage>(entity)
        .map_or(actor, |l| l.key);
    // V3 (A8): pot_firing 500 from E1 on day 1 falls below its 400 threshold after ~67.6 days unused;
    // E2 and its production record sit on day 68 (still held, ~401) and decay runs to day 70 + 240 (~398).
    let last = 70 * DAY_TICKS + 240;
    // Choose a reproducible keyed draw that exposes the replay as an actual rediscovery.
    let seed = (0..64)
        .find(|seed| {
            keyed_below(
                *seed,
                STREAM_KNOWLEDGE,
                key,
                last,
                0x3_0000 + (u32::from(tech) << 8),
                0,
                6,
            ) == 0
        })
        .expect("catch-up win fixture");
    engine.resources.world_seed = seed;
    engine.resources.current_tick = (DAY_TICKS..DAY_TICKS + 240)
        .find(|tick| {
            keyed_below(
                seed,
                STREAM_KNOWLEDGE,
                key,
                *tick,
                0x2_1000 + u32::from(tech),
                0,
                6,
            ) == 0
        })
        .expect("a deterministic win");
    let evidence = record(&mut engine, actor, pot);
    mark("g", "E1");
    practice(&mut engine, entity, actor, evidence);
    assert!(engine
        .world
        .get::<&Knowledge>(entity)
        .expect("knowledge")
        .practises(tech));
    let rule = engine
        .resources
        .rules
        .colony
        .and_then(|c| c.knowledge)
        .expect("knowledge rules");
    let mut second = None;
    for tick in (68 * DAY_TICKS..=last).step_by(rule.decay_interval as usize) {
        engine.resources.current_tick = tick;
        if tick == 68 * DAY_TICKS {
            // Forming an unfired pot produces discovery evidence for pot_firing,
            // and only reinforces the separate pot_forming node.
            engine
                .resources
                .colony
                .made_by
                .insert(actor, vec![(1, pot, 2, 0), (68, pot, 2, 0)]);
            let evidence = record(&mut engine, actor, pot);
            second = Some(evidence);
            mark("g", "E2");
            practice(&mut engine, entity, actor, evidence);
            scan(&mut engine);
            assert!(
                !processed(&engine, actor, "pot_firing", evidence),
                "g: held"
            );
        }
        KnowledgeDecaySystem.tick(&mut engine.world, &mut engine.resources);
    }
    assert!(!engine
        .world
        .get::<&Knowledge>(entity)
        .expect("knowledge")
        .practises(tech));
    mark("g", "natural_decay_while_E2_recent");
    scan(&mut engine);
    let second = second.expect("second event");
    assert!(
        !processed(&engine, actor, "pot_firing", second),
        "g: obsolete evidence"
    );
    assert!(!engine
        .world
        .get::<&Knowledge>(entity)
        .expect("knowledge")
        .practises(tech));
    let bytes = sim_systems::save::save(&mut engine).expect("save after loss");
    let mut loaded = sim_systems::save::load(&bytes).expect("load after loss");
    assert_eq!(
        loaded
            .resources
            .colony
            .practice_evidence
            .generation(actor, tech),
        1
    );
    assert!(!loaded
        .resources
        .colony
        .practice_evidence
        .claim(actor, tech, second));
    let loaded_entity = loaded
        .world
        .query::<&Agent>()
        .iter()
        .find(|(_, a)| a.id == actor)
        .expect("loaded actor")
        .0;
    grant(&mut loaded, loaded_entity, "pot_forming");
    grant(&mut loaded, loaded_entity, "fire_keeping");
    let new = record(&mut loaded, actor, pot);
    assert_ne!(new, second, "g: evidence sequence survives load");
    practice(&mut loaded, loaded_entity, actor, new);
    assert!(
        processed(&loaded, actor, "pot_firing", new),
        "g: new evidence"
    );
    mark("end", "end");
}
