//! Anchor tail for format 29. The historical world column stays byte-compatible.
use hecs::World;
use sim_core::colony::knowledge::{DecayAnchor, Knowledge, KnowledgeId};

pub(super) type Anchors = Vec<(u64, KnowledgeId, DecayAnchor)>;

pub(super) fn capture(world: &World) -> Anchors {
    let mut anchors = Vec::new();
    for (entity, knowledge) in world.query::<&Knowledge>().iter() {
        let entity = entity.to_bits().get();
        anchors.extend(
            knowledge
                .entries()
                .iter()
                .map(|entry| (entity, entry.id(), entry.anchor())),
        );
    }
    anchors.sort_unstable_by_key(|&(entity, node, _)| (entity, node));
    anchors
}

pub(super) fn restore(world: &World, tick: u64, anchors: Option<Anchors>) -> Result<(), String> {
    let Some(anchors) = anchors else {
        for (_, knowledge) in world.query::<&mut Knowledge>().iter() {
            knowledge.migrate_anchors(tick);
        }
        return Ok(());
    };
    let mut holders: Vec<_> = world
        .query::<&Knowledge>()
        .iter()
        .map(|(entity, _)| (entity.to_bits().get(), entity))
        .collect();
    holders.sort_unstable_by_key(|&(id, _)| id);
    let mut saved = anchors.into_iter();
    for (id, entity) in holders {
        let mut knowledge = world
            .get::<&mut Knowledge>(entity)
            .map_err(|e| e.to_string())?;
        for index in 0..knowledge.entries().len() {
            let entry = knowledge.entries()[index];
            let Some((saved_id, node, anchor)) = saved.next() else {
                return Err("missing knowledge retention anchor".into());
            };
            if saved_id != id
                || node != entry.id()
                || anchor.tick > tick
                || anchor.proficiency < entry.proficiency
                || anchor.proficiency > 1000
            {
                return Err("invalid knowledge retention anchor".into());
            }
            knowledge.restore_anchor(node, anchor);
        }
    }
    if saved.next().is_some() {
        return Err("extra knowledge retention anchor".into());
    }
    Ok(())
}
