//! Published C2-b format23 admission under a C3-appended catalog.
use super::*;

#[test]
fn format23_requires_exact_published_revision_and_preserved_c2_suffix() {
    let catalog = Catalog::from_sources(RawSources::bundled(), None).expect("catalog");
    assert!(identities_preserved(&catalog));
    assert!(accepts_catalog(REVISION, &catalog).expect("genuine published revision"));
    assert!(!accepts_catalog("unknown23", &catalog).expect("unknown revision"));
    assert!(
        !accepts_catalog(&REVISION.replace("231728", "231729"), &catalog)
            .expect("near-miss revision")
    );
    let mut sources = RawSources::bundled();
    let source = sources
        .sources
        .iter_mut()
        .find(|source| source.name == "items.ron")
        .expect("items source");
    let text = std::str::from_utf8(&source.bytes).expect("utf8");
    source.bytes = text
        .replace(
            "serde_name: \"Limestone\"",
            "serde_name: \"OtherLimestone\"",
        )
        .into_bytes();
    let changed = Catalog::from_sources(sources, None).expect("otherwise valid edited identity");
    assert!(
        !identities_preserved(&changed),
        "the C2 suffix is part of authenticated history"
    );
}

#[test]
fn genuine_c2b_save_requires_life_clock() {
    let Ok(path) = std::env::var("C3_C2B_SAVE_PATH") else {
        return;
    };
    sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
        .expect("bundled catalog");
    // Given the published C2-b binary's actual format23 output.
    let bytes = std::fs::read(path).expect("genuine C2-b fixture");
    assert_eq!(&bytes[8..12], &23_u32.to_le_bytes());
    let envelope: super::super::Envelope =
        super::super::decode(super::super::read_header(&bytes).expect("header")).expect("envelope");
    assert_eq!(envelope.revision, REVISION);
    let _old: super::super::Body = super::super::decode(&envelope.payload).expect("genuine body");
    // Pre-31 colony fixtures authenticate but cannot be converted to the life clock.
    let mut registered = false;
    let refused = super::super::load_with(&bytes, |_| registered = true)
        .err()
        .expect("pre-life-clock colony save must be refused");
    assert_eq!(refused, super::super::SaveError::LifeClock { found: 23 });
    assert_eq!(
        refused.to_string(),
        "colony save format 23 predates the life clock (format 31: 1,200-tick days, ages in seasons) and cannot be converted; start a new colony"
    );
    assert!(!registered, "refused saves must not register systems");
}
