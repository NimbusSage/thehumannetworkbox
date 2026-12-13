use super::EraSpec;

pub const SPEC: EraSpec = EraSpec {
    name: "stellar-network",
    discoveries: &["star_lifting", "stellar_remix", "corona_mining"],
    pop_threshold: 710,
};
