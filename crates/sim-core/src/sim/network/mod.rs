//! The network game layer: player companies, direct control, civ orders
//! and the admin log. See `docs/NETWORKBOX.md`.
//!
//! A `Company` is a player (or AI) faction bound to one lineage. The
//! host validates every order: a player may only order a company they
//! own, and may only move/build for that company's people.

pub mod company;
pub mod control;
pub mod orders;
pub mod relations;

pub use company::{company_json, Company, CompanyKind, CompanyState, IncidentRecord, PacketRoute, SatelliteRecord, SeenCircle};
pub use control::NetworkState;
pub use orders::{AdminLogEntry, CivOrder, DirectOrder, HostileAction};
pub use relations::{pair_key, Relation, RelationEntry, TRUCE_TICKS};

/// How often the network tick runs (ticks).
pub const NETWORK_TICK_EVERY: u64 = 600;

/// Build catalog: (slug, label, cost, power use, bandwidth, range).
/// Power use and bandwidth are per working site. Range is in tiles,
/// Chebyshev distance from the site to a town centre.
/// Hyperscalers are a build path for every company, not a faction:
/// `datacenter` (regional) then `ai_core` (hyperscale campus).
/// The space path is universal too: `gps_ground_station` gives
/// positioning precision, then `satellite_uplink`, `orbital_relay`
/// and `deep_space_relay` trade rising latency for huge range and
/// bandwidth. These are ground control sites for a sky fleet; the
/// sky layer and fog of war are design only, not built yet.
pub const NETWORK_BUILDINGS: &[(&str, &str, u64, i64, u64, i32)] = &[
    // slug, label, cost, power use (-1 means it makes power), bandwidth, range
    ("telephone_pole", "Telegraph / phone line", 15, 0, 5, 12),
    ("tower", "Signal tower", 30, 1, 12, 18),
    ("radio_tower", "Radio tower", 45, 2, 25, 26),
    ("post_office", "Exchange office", 35, 1, 15, 10),
    ("power_plant", "Power plant", 60, -50, 0, 40),
    ("substation", "Substation", 25, -10, 5, 18),
    ("factory", "Hardware factory", 50, 6, 2, 6),
    ("datacenter", "Regional data centre", 120, 18, 80, 20),
    ("ai_core", "Hyperscale campus", 300, 45, 220, 30),
    ("satellite_dish", "Satellite dish", 70, 3, 40, 34),
    ("gps_ground_station", "GPS ground station", 90, 4, 30, 45),
    ("satellite_uplink", "Satellite uplink", 140, 6, 70, 60),
    ("orbital_relay", "Orbital relay", 220, 10, 130, 90),
    ("deep_space_relay", "Deep-space relay", 360, 16, 240, 140),
];

/// Stats for one catalog slug, if any.
pub fn building_stats(slug: &str) -> Option<(u64, i64, u64, i32)> {
    NETWORK_BUILDINGS
        .iter()
        .find(|(s, _, _, _, _, _)| *s == slug)
        .map(|(_, _, cost, power, bw, range)| (*cost, *power, *bw, *range))
}
