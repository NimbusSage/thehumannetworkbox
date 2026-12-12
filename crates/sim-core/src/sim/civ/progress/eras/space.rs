use super::EraSpec;

pub const SPEC: EraSpec = EraSpec {
    name: "cloud-streaming",
    discoveries: &["spaceflight", "satellite_network", "telescopes"],
    pop_threshold: 130,
};
