//! M4's knowledge rule (goal 3.2–3.4, ADR 0024–0026; `ColonyRule::knowledge`).
//! Every number here is a calibration candidate (goal §10, M4 DECISIONS).
use serde::{Deserialize, Serialize};

/// Tunables of knowledge: the channels, forgetting, discovery and the
/// aggregate. `None` in the M1–M3 colony rules; every knowledge system returns
/// at once without it, and the job layer then gates nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeRule {
    /// Clock minute of the evening telling (goal 3.3: at the hearth gathering).
    pub oral_minute: u32,
    /// Who is gathered: within this Chebyshev distance of the hearth, or in the hall.
    pub gather_radius: u32,
    /// Proficiency ‰ a listener gains (goal 3.3: 350).
    pub oral_gain: u16,
    /// Chance ‰ a telling takes (goal 3.3: 500).
    pub oral_chance_permille: u32,
    /// Extra chance ‰ when the teller knows storytelling (goal 3.3: +10 points = 100).
    pub storytelling_bonus_permille: u32,
    /// Youngest listener or learner, in years (goal 3.3: 10).
    pub learner_min_years: u64,
    // Legacy wire slot in the nested WorldRules payload.
    #[doc(hidden)]
    pub unused_days: u64,
    /// Ticks between forgetting steps (goal 3.3: 60).
    pub decay_interval: u64,
    // Legacy wire slot.
    #[doc(hidden)]
    pub decay: [u16; 5],
    /// Floor ‰ by source (goal 3.3: seeded and discovered 100, others 0).
    pub floor: [u16; 5],
    // Legacy wire slot.
    #[doc(hidden)]
    pub use_gain: u16,
    /// Ticks between discovery checks (goal 3.3: 240).
    pub discovery_interval: u64,
    /// Lowest novelty seeking ‰ of a discoverer (goal 3.3: 600).
    pub discovery_ns: u16,
    /// The most curious adults by novelty seeking are discoverers too, this
    /// share ‰ of them, at least one (goal 3.3 "top ≈ 20 %"; DECISIONS D19).
    pub discovery_top_permille: u32,
    /// One in this many checks succeeds, by difficulty 1–3 (goal 3.3: 40, 90, 200).
    pub discovery_odds: [u32; 3],
    /// Proficiency ‰ of a discovery (goal 3.3: 500).
    pub discovery_gain: u16,
    /// Ticks of one teaching session (goal 3.3: 60).
    pub session_ticks: u32,
    /// ‰ a session gives before fidelity (goal 3.3: 15).
    pub session_gain: u16,
    /// Fidelity ‰ of a teacher who knows instruction (goal 3.3: 950).
    pub fidelity: u32,
    /// Fidelity ‰ of a teacher without instruction (M4 DECISIONS D8).
    pub fidelity_untrained: u32,
    /// Fidelity bonus ‰ of a teacher at `master_at` or above (goal 3.3: × 1,100 ‰).
    pub master_permille: u32,
    /// Proficiency ‰ of a master teacher (goal 3.3: 800).
    pub master_at: u16,
    /// Most sessions a day per order (goal 3.3: 4).
    pub sessions_per_day: u8,
    /// Ticks between observation checks (goal 3.3: 30).
    pub observation_interval: u64,
    /// ‰ a watcher gains per check (goal 3.3: 5).
    pub observation_gain: u16,
    /// Chebyshev distance of a watcher from the practitioner (goal 3.3: 3).
    pub observation_radius: u32,
    /// Ticks between aggregates (goal 3.4: 240).
    pub aggregate_interval: u64,
    /// Days within which a holder counts as a practitioner (goal 3.4: 6).
    pub practice_days: u64,
    /// Practitioners for a stable node (goal 3.4: 3).
    pub stable_at: u16,
}

impl KnowledgeRule {
    /// The M4 values (goal 3.2–3.4; DECISIONS for the ones the goal leaves open).
    pub const M4: Self = Self {
        oral_minute: 1230,
        gather_radius: 16,
        oral_gain: 350,
        oral_chance_permille: 500,
        storytelling_bonus_permille: 100,
        learner_min_years: 10,
        unused_days: 6,
        decay_interval: 60,
        decay: [1, 1, 1, 2, 1],
        floor: [100, 100, 0, 0, 0],
        use_gain: 2,
        discovery_interval: 240,
        discovery_ns: 600,
        discovery_top_permille: 200,
        discovery_odds: [40, 90, 200],
        discovery_gain: 500,
        session_ticks: 60,
        session_gain: 15,
        fidelity: 950,
        fidelity_untrained: 700,
        master_permille: 1100,
        master_at: 800,
        sessions_per_day: 4,
        observation_interval: 30,
        observation_gain: 5,
        observation_radius: 3,
        aggregate_interval: 240,
        practice_days: 6,
        stable_at: 3,
    };

    /// The forgetting floor ‰ of an entry from `source`.
    pub const fn floor_of(&self, source: crate::colony::knowledge::Source) -> u16 {
        self.floor[source.table_index()]
    }
}

/// Data driving exponential retention and rusty work.
#[derive(Debug, Deserialize)]
pub struct RetentionRule {
    /// Physical knowledge half-life in simulation ticks.
    pub physical_half_life_ticks: u64,
    /// Cognitive knowledge half-life in simulation ticks.
    pub cognitive_half_life_ticks: u64,
    /// Divisor for the half-life of observed knowledge.
    pub observed_half_life_divisor: u64,
    /// Minimum entry margin as a share of the gap from threshold to full proficiency.
    pub entry_margin_permille: u16,
    /// Proportional gain per job, in permille of the gap to 1000.
    pub use_gain_permille_of_gap: u16,
    /// Lower boundary of rusty work, in permille of the practitioner threshold.
    pub rusty_threshold_permille: u16,
    /// Work done per tick by a rusty holder, in permille of normal.
    pub rusty_speed_permille: u16,
    /// Number of craft quality tiers lost by a rusty holder.
    pub rusty_quality_tiers: u8,
    /// Multiplier for gains earned while rusty.
    pub rusty_gain_multiplier: u16,
}

impl KnowledgeRule {
    /// The bundled calibration, shared by all knowledge-enabled rules.
    pub fn retention() -> &'static RetentionRule {
        static RETENTION: std::sync::OnceLock<RetentionRule> = std::sync::OnceLock::new();
        RETENTION.get_or_init(|| {
            ron::from_str(include_str!("../../data/colony/knowledge_retention.ron"))
                .expect("bundled knowledge retention calibration")
        })
    }
}

impl RetentionRule {
    /// Minimum proficiency eligible to do the work.
    pub fn rusty_threshold(&self, threshold: u16) -> u16 {
        (u32::from(threshold) * u32::from(self.rusty_threshold_permille)).div_ceil(1000) as u16
    }

    /// Gain from completing the work at the given proficiency.
    pub fn use_gain(&self, proficiency: u16, threshold: u16) -> u16 {
        let gain = (u32::from(1000u16.saturating_sub(proficiency))
            * u32::from(self.use_gain_permille_of_gap)
            + 500)
            / 1000;
        let multiplier =
            if proficiency < threshold && proficiency >= self.rusty_threshold(threshold) {
                self.rusty_gain_multiplier
            } else {
                1
            };
        (gain * u32::from(multiplier)).min(1000) as u16
    }
}
