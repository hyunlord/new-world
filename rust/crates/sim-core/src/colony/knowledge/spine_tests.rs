//! M-SPINE data validation, authored lanes and high-node identity regressions.
use super::*;
use crate::colony::content::{Catalog, NamedSource, RawSources};

#[test]
fn spine_knowledge_validator() {
    // Given an installed-size map with one additional authored node.
    let base = RawSources::bundled();
    let node = |status: &str, discover: &str| {
        format!(
        "(schema_version:1, absent_markers:[], knowledge:[(id:\"spine_probe\",lane:\"tools\",era:\"iron\",tier:4,status:{status},debt:Some(\"C3: missing station\"),threshold:300,prereqs:[],difficulty:1,discover:{discover},gates:[Recipe(\"future_smelting\")],marker_weight:0,seed:None,name_key:\"SPINE_PROBE\")])"
    )
    };
    let selected = |text: String| {
        Catalog::from_sources(
            base.clone(),
            Some(RawSources {
                sources: vec![NamedSource {
                    name: "knowledge.ron".into(),
                    bytes: text.into_bytes(),
                }],
            }),
        )
    };
    // When a connected gate dangles it is rejected; inert data keeps it as debt.
    assert!(selected(node("Connected", "[Practice(job_kind:\"craft\",count:1)]")).is_err());
    let wrong_workshop = node("Connected", "[Practice(job_kind:\"craft\",count:1)]")
        .replace("Recipe(\"future_smelting\")", "Workshop(\"log_wall\")");
    assert!(
        selected(wrong_workshop).is_err(),
        "workshop gates need a workshop completion"
    );
    let inert =
        selected(node("Inert", "[Practice(job_kind:\"craft\",count:1)]")).expect("inert node");
    // Then no unresolved inert gate can enable or block a runtime recipe.
    let added = inert.knowledge_defs().nodes.last().expect("node");
    assert_eq!(added.status, ContentStatus::Inert);
    assert!(added.gates.is_empty());
    assert_eq!(added.inert_gates, ["Recipe(\"future_smelting\")"]);
    assert!(
        selected(node("Inert", "[]")).is_err(),
        "non-seeded content needs a cause"
    );
}

#[test]
fn spine_high_node_identity_does_not_alias_a_seeded_entry() {
    // Given two nodes whose historical five-bit ids would alias.
    let old = KnowledgeEntry::new(3, Source::Seeded, 600, 0);
    let high = KnowledgeEntry::new(35, Source::Migrant, 600, 0);
    // When packed entries are constructed, both id and source survive.
    assert_eq!((old.id(), old.source()), (3, Source::Seeded));
    assert_eq!((high.id(), high.source()), (35, Source::Migrant));
    // Then masks and personal-entry lookup keep the nodes independent.
    assert_eq!(bit(3) & bit(35), 0);
    assert_eq!(ids_of(bit(3) | bit(35)).collect::<Vec<_>>(), [3, 35]);
    assert_ne!(bit(128), bit(0), "upper ids never alias a low node");
}

#[test]
fn spine_eras_from_data() {
    // Given a 100/600 ladder authored differently from the bundled (FRAME1 F2 tuned) one.
    let text = include_str!("../../../data/colony/eras.ron")
        .replace(
            "transition_permille: 150, era_permille: 600",
            "transition_permille: 100, era_permille: 600",
        )
        .replace(
            "transition_permille: 20, era_permille: 50",
            "transition_permille: 100, era_permille: 600",
        )
        .replace(
            "transition_permille: 10, era_permille: 40",
            "transition_permille: 100, era_permille: 600",
        );
    assert_eq!(
        text.matches("era_permille: 600").count(),
        3,
        "fixture rewrites every post-founder era"
    );
    let eras = crate::colony::eras::EraCatalog::parse(&text).expect("eras");
    // When practitioners' coverage advances and then disappears, classification regresses.
    assert_eq!(eras.current(&[0, 1000, 0, 0]), (1, 2));
    assert_eq!(eras.current(&[0, 1000, 100, 0]), (2, 1));
    assert_eq!(eras.current(&[0, 1000, 600, 0]), (2, 2));
    assert_eq!(eras.current(&[0, 0, 0, 0]), (0, 2));
    assert_eq!(
        eras.current(&[1000, 0, 300, 0]),
        (0, 2),
        "transition cannot skip the next era"
    );
    // FRAME1 F2: the bundled RON advance rules need adults and every key technique.
    let bundled =
        crate::colony::eras::EraCatalog::parse(include_str!("../../../data/colony/eras.ron"))
            .expect("bundled eras");
    let held = |keys: &'static [&'static str]| move |name: &str| keys.contains(&name);
    assert_eq!(bundled.advanced(9, held(&["cultivation", "granary"])), None);
    assert_eq!(bundled.advanced(10, held(&["cultivation"])), None);
    assert_eq!(
        bundled.advanced(10, held(&["cultivation", "granary"])),
        Some((1, 2))
    );
    let town: &'static [&'static str] = &[
        "cultivation",
        "granary",
        "palisade",
        "food_preservation",
        "spinning",
        "timber_wall",
        "fence",
        "sickle",
    ];
    assert_eq!(bundled.advanced(19, held(town)), Some((2, 2)));
    assert_eq!(bundled.advanced(20, held(town)), Some((3, 2)));
    // Then legacy names resolve through data to the canonical lanes.
    assert_eq!(eras.lane_order("craft"), eras.lane_order("tools"));
    assert_eq!(eras.lane_order("mine"), eras.lane_order("tools"));
}

#[test]
fn c1_high_node_cache_and_entry_ids_survive_every_word_boundary() {
    let ids = [0, 31, 32, 63, 64, 95, 96, 127];
    let entries = ids
        .iter()
        .map(|&id| KnowledgeEntry::new(id, Source::Migrant, 1000, 17))
        .collect();
    let knowledge = Knowledge::from_entries(entries);
    assert_eq!(ids_of(knowledge.practice()).collect::<Vec<_>>(), ids);
    for id in ids {
        assert_eq!(knowledge.get(id).expect("independent entry").id(), id);
        assert!(knowledge.practises(id));
    }
    assert_ne!(bit(128), 0);
}

#[test]
fn c2_upper_half_nodes_remain_distinct_practitioner_bits() {
    // Given authored ordinals beyond the historical 128-bit capacity.
    let ids = [0, 63, 64, 127, 128, 191, 192, 255];
    let entries = ids
        .iter()
        .map(|&id| KnowledgeEntry::new(id, Source::Migrant, 1000, 17))
        .collect();
    // When the practitioner cache is built from the authoritative entries.
    let knowledge = Knowledge::from_entries(entries);
    // Then every ordinal survives independently, including the final u8 id.
    assert_eq!(ids_of(knowledge.practice()).collect::<Vec<_>>(), ids);
}
