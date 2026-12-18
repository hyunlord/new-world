//! Rusty knowledge and held will speeds compose before integer work-clock quantization.
use super::obedience::construction_units;
use crate::runtime::knowledge::{rusty, work_this_tick};
use hecs::{Entity, World};
use sim_core::colony::building_site::{
    BuildCause, BuildingPiece, BuildingSite, BuildingStatus, PiecePhase,
};
use sim_core::colony::chieftain::OrderKind;
use sim_core::colony::knowledge::{bit, Knowledge};
use sim_core::colony::obedience::{Band, HeldDecision, Model, Term};
use sim_core::colony::{BlueprintKind, ItemKind, Job, JobKind, JobStage};
use sim_core::components::{Agent, Position};
use sim_core::rules::{KnowledgeRule, WorldRules};
use sim_core::MaterialRegistry;
use sim_engine::SimResources;

fn fixture(taken_at: u64) -> (World, SimResources, Entity) {
    let mut res = SimResources::new(24, 24, MaterialRegistry::new());
    res.rules = WorldRules::colony(0);
    res.colony.buildings.sites.insert(
        0,
        BuildingSite {
            id: 0,
            template: "fixture_hut".into(),
            station: None,
            anchor: (5, 5),
            rotation: 0,
            footprint: (3, 3),
            pieces: vec![BuildingPiece {
                id: 0,
                kind: BlueprintKind::Hut,
                tile: (5, 5),
                size: (3, 3),
                phase: PiecePhase::Active,
            }],
            cause: BuildCause::Command,
            source_record: 0,
            placed_tick: 0,
            status: BuildingStatus::Building,
            completion_entry: None,
        },
    );
    let id = res
        .chieftain
        .record(
            OrderKind::Build {
                site: 0,
                priority: 1,
                max_workers: 1,
            },
            0,
        )
        .unwrap();
    let model = Model::authored().unwrap();
    let held = HeldDecision::new(
        &model,
        model.defaults().with(Term::Fatigue, 600).unwrap(),
        0,
    )
    .unwrap();
    assert_eq!(held.evaluation().band, Band::Delay);
    assert_eq!(held.evaluation().speed_permille, 700);
    assert!(held.ready_at() < 1000);
    res.chieftain.decisions.insert((id, 1), held);
    let mut world = World::new();
    let entity = world.spawn((
        Agent { id: 1 },
        Position::new(6, 6),
        Knowledge::default(),
        Job {
            kind: JobKind::Build { site: (6, 6) },
            stage: JobStage::Working { ticks_left: 10000 },
            taken_at,
            amount: 0,
            item: ItemKind::role("default_placeholder"),
            material: None,
            fetch: None,
            best_distance: 0,
            progress_tick: taken_at,
        },
    ));
    (world, res, entity)
}

#[test]
fn rusty_delayed_construction_multiplies_rates_independently_of_job_clock_phase() {
    assert_eq!(KnowledgeRule::retention().rusty_speed_permille, 700);
    for taken_at in 0..4 {
        let (world, mut res, entity) = fixture(taken_at);
        let mask = bit(0);
        assert!(rusty(&world, &res, entity, mask));
        let mut progress = 0;
        for tick in 1000..2000 {
            res.current_tick = tick;
            progress += construction_units(&world, &res, entity, mask);
        }
        assert_eq!(
            progress, 490,
            "700‰ will × 700‰ knowledge, taken_at={taken_at}"
        );
    }
}

#[test]
fn unowned_and_baseline_construction_keep_exact_legacy_knowledge_pulses() {
    for baseline in [false, true] {
        let (world, mut res, entity) = fixture(3);
        if baseline {
            res.rules = WorldRules::baseline(0);
        } else {
            res.chieftain.orders.clear();
        }
        for tick in 1000..2000 {
            res.current_tick = tick;
            assert_eq!(
                construction_units(&world, &res, entity, bit(0)),
                u32::from(work_this_tick(&world, &res, entity, bit(0))),
                "baseline={baseline}, tick={tick}"
            );
        }
    }
}
