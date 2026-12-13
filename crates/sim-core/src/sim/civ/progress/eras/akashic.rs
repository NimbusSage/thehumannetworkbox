use super::EraSpec;

pub const SPEC: EraSpec = EraSpec {
    name: "akashic-archive",
    discoveries: &["akashic_index", "memory_of_stars", "living_archive"],
    pop_threshold: 1260,
};
