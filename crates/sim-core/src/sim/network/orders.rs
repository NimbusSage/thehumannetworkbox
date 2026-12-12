use serde::{Deserialize, Serialize};

/// One entry in the public admin log. Admin (god) actions are never
/// secret: every player can read this list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdminLogEntry {
    pub tick: u64,
    pub actor: String,
    pub action: String,
    pub detail: String,
}

/// A hostile act one company may do to another. The sim checks the
/// relation between the two companies first: hostility is legal only
/// against rivals, at war, or under embargo. Doing it under an
/// alliance, trade pact or truce is a betrayal and costs deep trust,
/// and the act is refused while the bond holds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HostileAction {
        /// Wire word: `raid`, `sabotage`, `botnet`, `power_cut`,
    /// `expose`, `patch`, `audit`, `darknet`, `sell_kit`.
    pub kind: String,
    /// Target company id (or lineage, as elsewhere).
    pub target_company: String,
    /// Building id to hit, for `sabotage` / `power_cut`. `None` hits
    /// the nearest site of the target company to (x, y).
    pub building_id: Option<u32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl HostileAction {
    pub fn parse_kind(s: &str) -> Option<&'static str> {
        Some(match s {
            "raid" => "raid",
            "sabotage" | "attack" => "sabotage",
            "botnet" | "ddos" => "botnet",
            "power_cut" | "cut_power" => "power_cut",
            "expose" => "expose",
            "patch" | "repair_site" => "patch",
            "audit" => "audit",
            "darknet" | "onion" => "darknet",
            "sell_kit" | "kit" => "sell_kit",
            _ => return None,
        })
    }

    /// Damage dealt to the target site, as a fraction of its integrity.
    pub fn damage(kind: &str) -> f32 {
        match kind {
            "sabotage" => 0.35,
            "power_cut" => 0.25,
            "botnet" => 0.15,
            "raid" => 0.30,
            _ => 0.0,
        }
    }
}

/// Direct control: an order for specific people/units of a company.
/// Empire-Earth style click-to-move. The sim validates ownership:
/// only living people of the company's lineage can receive it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectOrder {
    /// Walk to this point and stay near it (work / gather / build there).
    Move { x: i32, y: i32 },
    /// Walk to this point (scout / expand the network there).
    Scout { x: i32, y: i32 },
    /// Guard this point (defend a site or town).
    Guard { x: i32, y: i32 },
    /// Meet / follow the living person with this target id.
    Follow { target: u32 },
    /// Stop: drop the current intent and rest where you are.
    Stop,
}

impl DirectOrder {
    /// The directive word the organism brain already understands.
    pub fn directive(self) -> &'static str {
        match self {
            DirectOrder::Move { .. } => "settle",
            DirectOrder::Scout { .. } => "explore",
            DirectOrder::Guard { .. } => "defend",
            DirectOrder::Follow { .. } => "socialize",
            DirectOrder::Stop => "rest",
        }
    }

    pub fn parse(kind: &str) -> Option<DirectKind> {
        Some(match kind {
            "move" => DirectKind::Move,
            "scout" => DirectKind::Scout,
            "guard" => DirectKind::Guard,
            "follow" => DirectKind::Follow,
            "stop" => DirectKind::Stop,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectKind {
    Move,
    Scout,
    Guard,
    Follow,
    Stop,
}

/// Civ-level order: one standing order for a whole company. Reuses the
/// directive + strategy system the AI already obeys, so it is cheap
/// and deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CivOrder {
    /// Grow coverage: explore and settle new towns.
    Expand,
    /// Defend sites and towns.
    Defend,
    /// Sell capacity / run trade caravans.
    Trade,
    /// Learn fast: favour research and teaching.
    Research,
    /// Harden sites (security posture; slice 2 makes it bite).
    Harden,
    /// Scout the map.
    Explore,
    /// Rest / hold position.
    Rest,
}

impl CivOrder {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "expand" | "grow" => Self::Expand,
            "defend" => Self::Defend,
            "trade" | "sell" => Self::Trade,
            "research" | "learn" => Self::Research,
            "harden" | "fortify" => Self::Harden,
            "explore" | "scout" => Self::Explore,
            "rest" | "hold" => Self::Rest,
            _ => return None,
        })
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Expand => "expand",
            Self::Defend => "defend",
            Self::Trade => "trade",
            Self::Research => "research",
            Self::Harden => "harden",
            Self::Explore => "explore",
            Self::Rest => "rest",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Expand => "Expand coverage",
            Self::Defend => "Defend sites",
            Self::Trade => "Sell capacity",
            Self::Research => "Research fast",
            Self::Harden => "Harden security",
            Self::Explore => "Scout",
            Self::Rest => "Hold / rest",
        }
    }

    /// The strategy word `cmd_guide` already accepts (plus the two it
    /// does not: those map onto existing strategies here).
    pub fn strategy(self) -> &'static str {
        match self {
            Self::Expand => "settle",
            Self::Defend => "defend",
            Self::Trade => "trade",
            Self::Research => "hunt",
            Self::Harden => "defend",
            Self::Explore => "explore",
            Self::Rest => "settle",
        }
    }

    pub const ALL: [CivOrder; 7] = [
        CivOrder::Expand,
        CivOrder::Defend,
        CivOrder::Trade,
        CivOrder::Research,
        CivOrder::Harden,
        CivOrder::Explore,
        CivOrder::Rest,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_parse_and_map() {
        assert_eq!(CivOrder::parse("expand"), Some(CivOrder::Expand));
        assert_eq!(CivOrder::parse("harden"), Some(CivOrder::Harden));
        assert_eq!(CivOrder::parse("nope"), None);
        for o in CivOrder::ALL {
            assert_eq!(CivOrder::parse(o.slug()), Some(o));
        }
        assert_eq!(DirectOrder::Scout { x: 1, y: 2 }.directive(), "explore");
    }
}
