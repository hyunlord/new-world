//! Individual discovery evidence, independent of the daily work totals.
use super::{knowledge::day_of, ItemKind};
use crate::components::AgentId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
/// A stable ID for one recorded work step.
pub struct EvidenceId(u64);

#[derive(Debug, Clone, Serialize, Deserialize)]
/// The items made or used in one work step.
pub struct Evidence {
    /// The ID allocated when the step was recorded.
    pub id: EvidenceId,
    /// The simulation tick at which the work happened.
    pub tick: u64,
    /// Items tagged as made (true) or used (false).
    pub kinds: Vec<(ItemKind, bool)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Generation {
    number: u64,
    first_evidence: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
/// Recent work, consumed draws, and the generation of each person's knowledge.
pub struct PracticeEvidence {
    next_id: u64,
    events: BTreeMap<AgentId, Vec<Evidence>>,
    processed: BTreeSet<(AgentId, u8, EvidenceId)>,
    generations: BTreeMap<(AgentId, u8), Generation>,
}

impl PracticeEvidence {
    /// Record one work step. A step can make and use several items.
    pub fn record(
        &mut self,
        person: AgentId,
        tick: u64,
        kinds: Vec<(ItemKind, bool)>,
    ) -> EvidenceId {
        let id = EvidenceId(self.next_id);
        self.next_id += 1;
        self.events
            .entry(person)
            .or_default()
            .push(Evidence { id, tick, kinds });
        id
    }

    /// The person's events in recording order.
    pub fn events(&self, person: AgentId) -> &[Evidence] {
        self.events.get(&person).map_or(&[], Vec::as_slice)
    }

    /// Find a recorded event by its ID and owner.
    pub fn event(&self, person: AgentId, id: EvidenceId) -> Option<&Evidence> {
        let events = self.events(person);
        let index = events.binary_search_by_key(&id, |event| event.id).ok()?;
        events.get(index)
    }

    /// Consume a draw only after the caller has established eligibility.
    pub fn claim(&mut self, person: AgentId, node: u8, id: EvidenceId) -> bool {
        self.generations
            .get(&(person, node))
            .is_none_or(|generation| id.0 >= generation.first_evidence)
            && self.processed.insert((person, node, id))
    }

    /// Whether this event has already supplied a draw for the person and node.
    pub fn processed(&self, person: AgentId, node: u8, id: EvidenceId) -> bool {
        self.processed.contains(&(person, node, id))
    }

    /// How many times this person has lost practice of this node.
    pub fn generation(&self, person: AgentId, node: u8) -> u64 {
        self.generations
            .get(&(person, node))
            .map_or(0, |g| g.number)
    }

    /// The first ID eligible in the new generation is the next one to be issued.
    pub fn forget(&mut self, person: AgentId, node: u8) {
        let generation = self.generations.entry((person, node)).or_default();
        generation.number += 1;
        generation.first_evidence = self.next_id;
    }

    /// Drop expired evidence and state for people no longer present.
    pub fn retain_recent(&mut self, alive: &BTreeSet<AgentId>, today: u16, days: u16) {
        self.events.retain(|person, events| {
            events.retain(|event| today.saturating_sub(day_of(event.tick)) < days);
            alive.contains(person) && !events.is_empty()
        });
        self.processed.retain(|(person, _, id)| {
            self.events
                .get(person)
                .is_some_and(|events| events.binary_search_by_key(id, |event| event.id).is_ok())
        });
        self.generations
            .retain(|(person, _), _| alive.contains(person));
    }
}
