use serde::{Deserialize, Serialize};

/// The six starting company types. Each is a real part of how networks
/// work today, from the lit corporate side to the dark underground.
/// PG only: black-hat play is exploits, botnets and onion relays,
/// never real-world harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanyKind {
    /// Corporate ISP / telco: backbone, towers, exchanges. Sells bandwidth.
    Isp,
    /// Hardware vendor: factories for routers, phones, cables, chips.
    Vendor,
    /// White-hat security firm: patches faults, hunts attacks, gains trust.
    WhiteHat,
    /// Black-hat collective: botnets, exploits, onion networks, darknet markets.
    BlackHat,
    /// Community mesh network: cheap local wireless, open access.
    CommunityMesh,
    /// Regulator / standards body: spectrum, laws, taxes, bans.
    Regulator,
}

impl CompanyKind {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "isp" | "telco" | "corporate_isp" => Self::Isp,
            "vendor" | "hardware_vendor" => Self::Vendor,
            "white_hat" | "security" => Self::WhiteHat,
            "black_hat" | "gray_hat" | "grey_hat" => Self::BlackHat,
            "community_mesh" | "mesh" => Self::CommunityMesh,
            "regulator" | "standards" => Self::Regulator,
            _ => return None,
        })
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Isp => "isp",
            Self::Vendor => "vendor",
            Self::WhiteHat => "white_hat",
            Self::BlackHat => "black_hat",
            Self::CommunityMesh => "community_mesh",
            Self::Regulator => "regulator",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Isp => "Corporate ISP / Telco",
            Self::Vendor => "Hardware Vendor",
            Self::WhiteHat => "White Hat Security",
            Self::BlackHat => "Black Hat Collective",
            Self::CommunityMesh => "Community Mesh",
            Self::Regulator => "Regulator / Standards Body",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Self::Isp => "Lay lines and towers, sell bandwidth to every town you reach.",
            Self::Vendor => "Build factories. Sell routers, phones and cable to everyone.",
            Self::WhiteHat => "Patch faults, stop attacks, earn trust. Strong when others suffer.",
            Self::BlackHat => "Underground and fast: botnets, exploits, onion relays. Rich, risky, hunted.",
            Self::CommunityMesh => "Cheap local wireless and open access. Small range, deep local trust.",
            Self::Regulator => "Spectrum, laws and standards. Weak sales, strong rules.",
        }
    }

    /// Strength, in one plain sentence for the panel.
    pub fn strength(self) -> &'static str {
        match self {
            Self::Isp => "Strongest bandwidth and sales. Great with many users.",
            Self::Vendor => "Cheap kit for itself. Sells cheap kit to partners.",
            Self::WhiteHat => "Fewest faults. Repairs partner sites and gains trust.",
            Self::BlackHat => "Fast darknet money. Botnets hurt rivals.",
            Self::CommunityMesh => "Cheapest towers and longest local range. Deep local trust.",
            Self::Regulator => "Earns spectrum fees from every wireless rival.",
        }
    }

    /// Weakness, in one plain sentence for the panel.
    pub fn weakness(self) -> &'static str {
        match self {
            Self::Isp => "Uses much power. Slow to learn new tricks.",
            Self::Vendor => "Its factory sites carry little data.",
            Self::WhiteHat => "Low sales. Weak when nothing goes wrong.",
            Self::BlackHat => "Trust falls over time. Others hunt it.",
            Self::CommunityMesh => "Little bandwidth. Needs many small sites.",
            Self::Regulator => "Sells no bandwidth to users. Needs other companies.",
        }
    }

    /// Starting funds in treasury credits.
    pub fn start_funds(self) -> u64 {
        match self {
            Self::Isp => 300,
            Self::Vendor => 250,
            Self::WhiteHat => 200,
            Self::BlackHat => 350,
            Self::CommunityMesh => 120,
            Self::Regulator => 150,
        }
    }

    pub const ALL: [CompanyKind; 6] = [
        CompanyKind::Isp,
        CompanyKind::Vendor,
        CompanyKind::WhiteHat,
        CompanyKind::BlackHat,
        CompanyKind::CommunityMesh,
        CompanyKind::Regulator,
    ];
}

/// One live company in the world.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Company {
    pub id: String,
    pub kind: CompanyKind,
    /// The lineage (tribe) this company controls.
    pub lineage: String,
    pub name: String,
    /// Player id ("host", "p2", ...) or "ai" for an AI company.
    pub owner: String,
    pub treasury: u64,
    /// People connected to this company's network (slice 2 maintains it;
    /// slice 1 counts the lineage population as a stand-in).
    pub users: u64,
    /// Trust 0..=100. White hats gain it by helping; black hats lose it.
    pub trust: f32,
    /// Score for the optional local leaderboard.
    pub score: u64,
    pub founded_tick: u64,
    /// Set when the company has no living people and no site: the player
    /// may refound (start a new company of the same kind) at a cost.
    pub defeated: bool,
    /// Living people of this company's lineage (all of them).
    #[serde(default)]
    pub population: u64,
    /// People in towns this company serves (the score that matters).
    #[serde(default)]
    pub connected_users: u64,
    #[serde(default)]
    pub power_supply: u64,
    #[serde(default)]
    pub power_demand: u64,
    /// Total bandwidth of working sites, after power and kind effects.
    #[serde(default)]
    pub bandwidth: u64,
    #[serde(default)]
    pub bandwidth_used: u64,
    #[serde(default)]
    pub sites: u64,
    #[serde(default)]
    pub towns_connected: u64,
    #[serde(default)]
    pub has_datacenter: bool,
    #[serde(default)]
    pub has_ai_core: bool,
    /// True when the company runs a GPS ground station (slice 4).
    #[serde(default)]
    pub has_gps: bool,
    #[serde(default)]
    pub has_satellite_uplink: bool,
    #[serde(default)]
    pub has_orbital_relay: bool,
    #[serde(default)]
    pub has_deep_space_relay: bool,
    /// Positioning precision 0..=100 from GPS and space sites.
    #[serde(default)]
    pub gps_precision: u64,
    /// modelled space-link delay in milliseconds (40 base).
    #[serde(default)]
    pub orbit_latency_ms: u64,
    /// Security and fault incidents suffered in total.
    #[serde(default)]
    pub incidents: u64,
    #[serde(default)]
    pub last_incident_tick: Option<u64>,
    #[serde(default)]
    pub last_incident_kind: String,
    /// Settled promises: alliances and pacts both sides agreed to.
    #[serde(default)]
    pub kept_promises: u64,
    #[serde(default)]
    pub betrayals: u64,
    /// Sites a white-hat company repaired for others (or itself).
    #[serde(default)]
    pub patches_done: u64,
    /// Spectrum fees a regulator has collected.
    #[serde(default)]
    pub spectrum_fees: u64,
    /// Standing civ order slug ("expand", "trade", ...), empty if none.
    #[serde(default)]
    pub order: String,
    /// Slice 5 faction act cooldown end ticks (0 = ready now).
    #[serde(default)]
    pub patch_until_tick: u64,
    #[serde(default)]
    pub audit_until_tick: u64,
    #[serde(default)]
    pub darknet_until_tick: u64,
    /// Cooldowns for the two acts that had none, so no act can be
    /// spammed for free trust or money.
    #[serde(default)]
    pub expose_until_tick: u64,
    #[serde(default)]
    pub sell_kit_until_tick: u64,
    /// Money earned from the darknet act (black hat).
    #[serde(default)]
    pub darknet_income: u64,
    /// Kit sales credited when a partner builds with a vendor discount.
    #[serde(default)]
    pub kit_sold: u64,
    /// Audits done (regulator).
    #[serde(default)]
    pub audits_done: u64,
    /// The standing contract: kind slug ("" = none yet), progress,
    /// target, reward, and how many were completed.
    #[serde(default)]
    pub contract: String,
    #[serde(default)]
    pub contract_progress: u64,
    #[serde(default)]
    pub contract_target: u64,
    #[serde(default)]
    pub contract_reward: u64,
    #[serde(default)]
    pub contracts_done: u64,
    /// Company-wide infrastructure level (0..=5): each level adds
    /// bandwidth and reach to every site. Bought with `upgrade_infra`.
    #[serde(default)]
    pub infra_level: u64,
}

impl Company {
    pub fn new(
        id: String,
        kind: CompanyKind,
        lineage: String,
        name: String,
        owner: String,
        tick: u64,
    ) -> Self {
        Self {
            id,
            kind,
            lineage,
            name,
            owner,
            treasury: kind.start_funds(),
            users: 0,
            trust: match kind {
                CompanyKind::Regulator | CompanyKind::WhiteHat => 70.0,
                CompanyKind::BlackHat => 30.0,
                _ => 50.0,
            },
            score: 0,
            founded_tick: tick,
            defeated: false,
            population: 0,
            connected_users: 0,
            power_supply: 0,
            power_demand: 0,
            bandwidth: 0,
            bandwidth_used: 0,
            sites: 0,
            towns_connected: 0,
            has_datacenter: false,
            has_ai_core: false,
            has_gps: false,
            has_satellite_uplink: false,
            has_orbital_relay: false,
            has_deep_space_relay: false,
            gps_precision: 0,
            orbit_latency_ms: 40,
            incidents: 0,
            last_incident_tick: None,
            last_incident_kind: String::new(),
            kept_promises: 0,
            betrayals: 0,
            patches_done: 0,
            spectrum_fees: 0,
            order: String::new(),
            patch_until_tick: 0,
            audit_until_tick: 0,
            darknet_until_tick: 0,
            expose_until_tick: 0,
            sell_kit_until_tick: 0,
            darknet_income: 0,
            kit_sold: 0,
            audits_done: 0,
            contract: String::new(),
            contract_progress: 0,
            contract_target: 0,
            contract_reward: 0,
            contracts_done: 0,
            infra_level: 0,
        }
    }
}

/// All companies plus the admin posture of the world. Saved with the world.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanyState {
    pub companies: Vec<Company>,
    /// Relations between company pairs (ally, trade pact, truce, rival,
    /// war, embargo) with trust. See `relations.rs`.
    #[serde(default)]
    pub relations: Vec<crate::sim::network::RelationEntry>,
    /// Spectrum fees, recent incidents and packet routes between towns,
    /// worked out by the network tick and kept for the save and the panel.
    #[serde(default)]
    pub incidents_log: Vec<IncidentRecord>,
    #[serde(default)]
    pub routes: Vec<PacketRoute>,
    /// Recent room chat, oldest first, capped. Shared with every player.
    #[serde(default)]
    pub chat: Vec<ChatMessage>,
    /// Sky satellites standing in for working space sites (slice 6).
    /// Rebuilt from the buildings by `refresh_satellites`, so a save
    /// keeps the last known sky list until the next network tick.
    #[serde(default)]
    pub satellites: Vec<SatelliteRecord>,
    /// Fog of war (slice 12): ground each company can see right now,
    /// as one circle per working site plus one small circle per
    /// served town. Rebuilt every network tick. Empty (a save from
    /// before this field, or before the first tick) means the web
    /// layer draws no fog until the next tick fills it.
    #[serde(default)]
    pub seen_circles: Vec<SeenCircle>,
    /// Remembered ground (slice 13): every company seen circle
    /// ever, one entry per distinct centre and radius. Grows by
    /// at most one entry per site per network tick and skips
    /// circles it already holds, so it stays short in practice.
    /// Old saves load with none. Phase 1 of fog (findings F-Q1).
    /// TODO slice 15: compressed bitsets on the wire. Phase 2.
    #[serde(default)]
    pub explored_circles: Vec<SeenCircle>,
    /// Per-site upgrade levels, keyed by building id (0 or absent = base).
    /// A level raises that site's bandwidth and reach; see `upgrade_site`.
    #[serde(default)]
    pub site_levels: Vec<(u32, u32)>,
    /// True when a player has claimed the admin role. Admin god tools
    /// need this plus the per-session token checked by the host app.
    pub admin_enabled: bool,
    /// Public log of admin actions (shown to every player).
    pub admin_log: Vec<crate::sim::network::AdminLogEntry>,
    pub next_company_seq: u64,
}

/// One chat line in a shared world. Player ids come from the room token;
/// the name is the speaker's company at the time.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatMessage {
    pub tick: u64,
    pub player: String,
    pub name: String,
    pub text: String,
}

/// One fault or attack a company suffered, kept short for the panel.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IncidentRecord {
    pub tick: u64,
    pub company_id: String,
    pub company_name: String,
    pub kind: String,
    pub detail: String,
}

/// A packet route between two served towns.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PacketRoute {
    pub a_company: String,
    pub b_company: String,
    pub a_town: u32,
    pub b_town: u32,
    pub bandwidth: u64,
}

/// One satellite in the sky list (slice 6). Derived from a working
/// space site: the ground site stays the real asset, this record is
/// its sky stand-in with a height, a reach, and a moving angle.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SatelliteRecord {
    pub company_id: String,
    pub company_name: String,
    /// Catalog slug of the ground site, e.g. `satellite_uplink`.
    pub kind: String,
    pub label: String,
    /// Position on its ring, 0..360 degrees. Moves as ticks pass.
    pub angle_deg: u64,
    /// Height above the ground, for the panel list.
    pub altitude_km: u64,
    /// Reach in tiles, from the ground site catalog range.
    pub coverage: u64,
    /// Reach in tiles right now (slice 11). Equals `coverage` in
    /// clear weather; halved in rain or storm, exactly like the
    /// town coverage rule in `tick_network`. The web ring draws
    /// this, so the ring tells the truth. Rebuilt every network
    /// tick with the record, like `angle_deg`.
    #[serde(default)]
    pub effective_coverage: u64,
    /// Ground site position in tiles (slice 7, for the map draw).
    #[serde(default)]
    pub ground_x: i32,
    #[serde(default)]
    pub ground_y: i32,
}

/// One seen-ground circle for the fog of war (slice 12). The
/// centre is a tile position and the radius is in tiles. A
/// company's seen ground is the union of its circles.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenCircle {
    pub company_id: String,
    pub x: i32,
    pub y: i32,
    pub radius: u32,
}

impl CompanyState {
    /// The upgrade level of one site (0 when never upgraded).
    pub fn level_of(&self, building_id: u32) -> u32 {
        self.site_levels
            .iter()
            .find(|(id, _)| *id == building_id)
            .map(|(_, level)| *level)
            .unwrap_or(0)
    }

    /// Set one site's upgrade level, replacing any earlier value.
    pub fn set_level(&mut self, building_id: u32, level: u32) {
        if let Some(entry) = self.site_levels.iter_mut().find(|(id, _)| *id == building_id) {
            entry.1 = level;
        } else {
            self.site_levels.push((building_id, level));
        }
    }

    pub fn by_lineage(&self, lineage: &str) -> Option<&Company> {
        self.companies.iter().find(|c| c.lineage == lineage)
    }
    pub fn by_lineage_mut(&mut self, lineage: &str) -> Option<&mut Company> {
        self.companies.iter_mut().find(|c| c.lineage == lineage)
    }
    pub fn by_owner(&self, owner: &str) -> Option<&Company> {
        self.companies.iter().find(|c| c.owner == owner)
    }
    pub fn kind_taken(&self, kind: CompanyKind) -> bool {
        self.companies.iter().any(|c| c.kind == kind && !c.defeated)
    }
}

/// Effective reach for the web layer (slice 11). Records built
/// before this field existed keep the full catalog reach until the
/// next network tick rebuilds them.
fn effective_of(s: &SatelliteRecord) -> u64 {
    if s.effective_coverage == 0 {
        s.coverage
    } else {
        s.effective_coverage
    }
}

/// The JSON the web client reads each frame: companies not yet defeated,
/// the admin posture, and the catalogs the command panel needs.
pub fn company_json(state: &CompanyState) -> serde_json::Value {
    let mut ranked: Vec<&Company> = state.companies.iter().collect();
    ranked.sort_by(|x, y| y.score.cmp(&x.score).then(x.id.cmp(&y.id)));
    let leaderboard: Vec<serde_json::Value> = ranked
        .iter()
        .enumerate()
        .map(|(i, c)| {
            serde_json::json!({
                "rank": i + 1, "id": c.id, "name": c.name, "kind": c.kind.slug(),
                "score": c.score, "connected_users": c.connected_users,
                "bandwidth": c.bandwidth, "trust": c.trust.round(),
                "defeated": c.defeated, "owner": c.owner,
            })
        })
        .collect();
    serde_json::json!({
        "admin_enabled": state.admin_enabled,
        "admin_log": state.admin_log.iter().rev().take(20).map(|e| serde_json::json!({
            "tick": e.tick, "actor": e.actor, "action": e.action, "detail": e.detail,
        })).collect::<Vec<_>>(),
        "companies": state.companies.iter().map(|c| serde_json::json!({
            "id": c.id,
            "kind": c.kind.slug(),
            "kind_label": c.kind.label(),
            "lineage": c.lineage,
            "name": c.name,
            "owner": c.owner,
            "treasury": c.treasury,
            "users": c.users,
            "trust": c.trust.round(),
            "score": c.score,
            "defeated": c.defeated,
            "founded_tick": c.founded_tick,
            "population": c.population,
            "connected_users": c.connected_users,
            "power_supply": c.power_supply,
            "power_demand": c.power_demand,
            "bandwidth": c.bandwidth,
            "bandwidth_used": c.bandwidth_used,
            "sites": c.sites,
            "towns_connected": c.towns_connected,
            "has_datacenter": c.has_datacenter,
            "has_ai_core": c.has_ai_core,
            "has_gps": c.has_gps,
            "has_satellite_uplink": c.has_satellite_uplink,
            "has_orbital_relay": c.has_orbital_relay,
            "has_deep_space_relay": c.has_deep_space_relay,
            "gps_precision": c.gps_precision,
            "orbit_latency_ms": c.orbit_latency_ms,
            "incidents": c.incidents,
            "last_incident_tick": c.last_incident_tick,
            "last_incident_kind": c.last_incident_kind,
            "kept_promises": c.kept_promises,
            "betrayals": c.betrayals,
            "patches_done": c.patches_done,
            "spectrum_fees": c.spectrum_fees,
            "order": c.order,
            "darknet_income": c.darknet_income,
            "kit_sold": c.kit_sold,
            "audits_done": c.audits_done,
            "contract": c.contract,
            "contract_label": crate::sim::network::CONTRACTS
                .iter()
                .find(|(slug, _, _, _)| *slug == c.contract)
                .map(|(_, label, _, _)| *label)
                .unwrap_or(""),
            "contract_progress": c.contract_progress,
            "contract_target": c.contract_target,
            "contract_reward": c.contract_reward,
            "contracts_done": c.contracts_done,
            "infra_level": c.infra_level,
            "infra_next_cost": crate::sim::network::infra_upgrade_cost(c.infra_level),
            "strength": c.kind.strength(),
            "weakness": c.kind.weakness(),
        })).collect::<Vec<_>>(),
        "kinds": CompanyKind::ALL.iter().map(|k| serde_json::json!({
            "slug": k.slug(), "label": k.label(), "blurb": k.blurb(),
            "strength": k.strength(), "weakness": k.weakness(),
            "taken": state.kind_taken(*k),
        })).collect::<Vec<_>>(),
        "relations": state.relations.iter().map(|r| serde_json::json!({
            "a": r.a, "b": r.b, "relation": r.relation.slug(),
            "relation_label": r.relation.label(), "trust": r.trust.round(),
            "since_tick": r.since_tick, "until_tick": r.until_tick,
            "proposed": r.proposed.map(|p| p.slug()),
            "proposed_by": r.proposed_by,
        })).collect::<Vec<_>>(),
        "relation_kinds": crate::sim::network::Relation::ALL.iter().map(|r| serde_json::json!({
            "slug": r.slug(), "label": r.label(),
            "needs_agreement": r.needs_agreement(),
            "allows_hostility": r.allows_hostility(),
        })).collect::<Vec<_>>(),
        "buildings": crate::sim::network::NETWORK_BUILDINGS.iter()
            .map(|(slug, label, cost, power_use, bandwidth, range)| serde_json::json!({
                "slug": slug, "label": label, "cost": cost,
                "power_use": power_use, "bandwidth": bandwidth, "range": range,
                "unlock_sites": crate::sim::network::build_unlock_sites(slug),
            }))
            .collect::<Vec<_>>(),
        "leaderboard": leaderboard,
        "incidents": state.incidents_log.iter().rev().take(12).map(|r| serde_json::json!({
            "tick": r.tick, "company_id": r.company_id, "company_name": r.company_name,
            "kind": r.kind, "detail": r.detail,
        })).collect::<Vec<_>>(),
        "routes": state.routes.iter().map(|r| serde_json::json!({
            "a_company": r.a_company, "b_company": r.b_company,
            "a_town": r.a_town, "b_town": r.b_town, "bandwidth": r.bandwidth,
        })).collect::<Vec<_>>(),
        "satellites": state.satellites.iter().map(|s| serde_json::json!({
            "company_id": s.company_id, "company_name": s.company_name,
            "kind": s.kind, "label": s.label, "angle_deg": s.angle_deg,
            "altitude_km": s.altitude_km, "coverage": s.coverage,
            "effective_coverage": effective_of(s),
            "ground_x": s.ground_x, "ground_y": s.ground_y,
        })).collect::<Vec<_>>(),
        "seen": state.seen_circles.iter().map(|s| serde_json::json!({
            "company_id": s.company_id, "x": s.x, "y": s.y, "r": s.radius,
        })).collect::<Vec<_>>(),
        "explored": state.explored_circles.iter().map(|s| serde_json::json!({
            "company_id": s.company_id, "x": s.x, "y": s.y, "r": s.radius,
        })).collect::<Vec<_>>(),
        "chat": state.chat.iter().skip(state.chat.len().saturating_sub(30)).map(|m| serde_json::json!({
            "tick": m.tick, "player": m.player, "name": m.name, "text": m.text,
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_starting_kind_parses_and_round_trips() {
        for kind in CompanyKind::ALL {
            assert_eq!(CompanyKind::parse(kind.slug()), Some(kind));
            assert!(!kind.label().is_empty() && !kind.blurb().is_empty());
        }
        assert_eq!(CompanyKind::parse("gray_hat"), Some(CompanyKind::BlackHat));
        assert_eq!(CompanyKind::parse("nope"), None);
    }
}
