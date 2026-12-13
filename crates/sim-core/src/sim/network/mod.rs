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

pub use company::{
    company_json, ChatMessage, Company, CompanyKind, CompanyState, IncidentRecord, PacketRoute,
    SatelliteRecord, SeenCircle,
};
pub use control::NetworkState;
pub use orders::{AdminLogEntry, CivOrder, DirectOrder, HostileAction};
pub use relations::{pair_key, Relation, RelationEntry, TRUCE_TICKS};

/// How often the network tick runs (ticks).
pub const NETWORK_TICK_EVERY: u64 = 1200;

/// The network tick interval in use. The host can tune pacing live with
/// `THB_NETWORK_TICK_EVERY` (60..=60000) without a rebuild; browser
/// builds always use the default. The value is cached after the first
/// read, so a run is deterministic.
pub fn network_tick_every() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static OVERRIDE: AtomicU64 = AtomicU64::new(0);
    let cached = OVERRIDE.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(n) = std::env::var("THB_NETWORK_TICK_EVERY")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|n| (60..=60_000).contains(n))
        {
            OVERRIDE.store(n, Ordering::Relaxed);
            return n;
        }
    }
    NETWORK_TICK_EVERY
}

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
    ("subsea_cable", "Undersea cable landing", 380, 8, 200, 220),
];

/// The standing contracts a company works through, one at a time:
/// (slug, label, base target, base reward). Targets and rewards grow with
/// every contract done, and the starting slot depends on the company, so
/// two players do not live the same sequence. Meeting one pays the
/// reward and starts the next.
pub const CONTRACTS: &[(&str, &str, u64, u64)] = &[
    ("serve_towns", "Serve towns at once", 3, 150),
    ("build_sites", "Run network sites", 3, 120),
    ("connect_people", "Reach connected people", 200, 180),
    ("earn", "Earn credits", 300, 200),
    ("trust", "Reach trust", 60, 160),
    ("ally", "Make an ally or merge", 1, 220),
    ("space", "Launch a satellite uplink", 1, 260),
    ("datacenter", "Run a data centre", 1, 240),
    ("power", "Keep every site powered", 1, 140),
    ("bandwidth", "Reach bandwidth", 100, 180),
    ("mapped", "Map ground with your network", 40, 160),
    ("rival", "Have a rival or war", 1, 120),
    ("merge", "Complete a merge", 1, 300),
];

/// How many working sites a company needs before a kind unlocks. The
/// network is a climb: a deep-space relay is not a first purchase.
pub fn build_unlock_sites(slug: &str) -> u64 {
    match slug {
        "radio_tower" | "datacenter" | "satellite_dish" => 3,
        "gps_ground_station" | "satellite_uplink" => 6,
        "orbital_relay" => 9,
        "deep_space_relay" | "subsea_cable" => 12,
        _ => 0,
    }
}

/// Price of the next infrastructure level, or None at the cap.
pub fn infra_upgrade_cost(level: u64) -> Option<u64> {
    if level >= 5 {
        None
    } else {
        Some(150 + 100 * level)
    }
}

/// Stats for one catalog slug, if any.
pub fn building_stats(slug: &str) -> Option<(u64, i64, u64, i32)> {    NETWORK_BUILDINGS
        .iter()
        .find(|(s, _, _, _, _, _)| *s == slug)
        .map(|(_, _, cost, power, bw, range)| (*cost, *power, *bw, *range))
}
