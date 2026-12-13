use serde::{Deserialize, Serialize};

/// How one company stands toward another. Relations are symmetric:
/// `Ally` and `TradePact` need both sides to agree (one proposes, the
/// other accepts). `Rival`, `War` and `Embargo` may be declared by one
/// side alone. `Truce` ends fighting for a time without friendship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Never set one. Neutral: trade at full price, no help, no harm.
    Neutral,
    /// Both sides agreed. Share coverage and defence. Strongest bond.
    Ally,
    /// Both sides agreed. Cheap trade and shared power/coverage routing.
    TradePact,
    /// Both sides agreed at the highest trust: the two networks act as
    /// one. Each side may give orders for the other's company too.
    Merge,
    /// Agreed stop to fighting. No attacks while it lasts.
    Truce,
    /// One-sided dislike. Sabotage and raids are legal, trust falls.
    Rival,
    /// Open war. Raids, sabotage and botnets are legal.
    War,
    /// Blocked: no trade or building sales between the two.
    Embargo,
}

/// One pair of companies and how they stand. Stored once per unordered
/// pair, keyed by sorted company ids, so both sides read the same truth.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationEntry {
    pub a: String,
    pub b: String,
    pub relation: Relation,
    /// 0..=100: how much each side trusts the other's word. Allies and
    /// trade partners gain it slowly. Breaking a truce or alliance and
    /// attacking under cover costs a lot. It gates good deals.
    pub trust: f32,
    /// The tick the relation last changed (for UI and expiry of truces).
    pub since_tick: u64,
    /// For `Truce`: the tick it ends. `None` for undecided-length bonds.
    pub until_tick: Option<u64>,
    /// A proposal waiting for the other side: `Some(relation)` means
    /// the proposer (tracked in `proposed_by`) wants it. The other
    /// company accepts or declines with `set_relation`.
    #[serde(default)]
    pub proposed: Option<Relation>,
    #[serde(default)]
    pub proposed_by: String,
}

/// Standing truce length in ticks (about 40 game days at 600 ticks/day
/// in the current pacing; a long peace).
pub const TRUCE_TICKS: u64 = 24_000;

impl Relation {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "neutral" | "none" => Self::Neutral,
            "ally" | "alliance" => Self::Ally,
            "trade_pact" | "partner" | "pact" => Self::TradePact,
            "merge" | "merged" | "fusenet" => Self::Merge,
            "truce" | "ceasefire" => Self::Truce,
            "rival" | "rivalry" => Self::Rival,
            "war" | "at_war" => Self::War,
            "embargo" | "blocked" | "blockade" => Self::Embargo,
            _ => return None,
        })
    }

    pub fn slug(self) -> &'static str {
        match self {
            Relation::Neutral => "neutral",
            Relation::Ally => "ally",
            Relation::TradePact => "trade_pact",
            Relation::Merge => "merge",
            Relation::Truce => "truce",
            Relation::Rival => "rival",
            Relation::War => "war",
            Relation::Embargo => "embargo",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Relation::Neutral => "Neutral",
            Relation::Ally => "Ally",
            Relation::TradePact => "Trade partner",
            Relation::Merge => "Merged network",
            Relation::Truce => "Truce",
            Relation::Rival => "Rival",
            Relation::War => "At war",
            Relation::Embargo => "Embargo",
        }
    }

    /// Relations that need the other side to agree first.
    pub fn needs_agreement(self) -> bool {
        matches!(
            self,
            Relation::Ally | Relation::TradePact | Relation::Truce | Relation::Merge
        )
    }

    /// Open hostility (raids, sabotage, botnets, power cuts) is legal
    /// only in these relations. Everywhere else the sim refuses it.
    pub fn allows_hostility(self) -> bool {
        matches!(self, Relation::Rival | Relation::War | Relation::Embargo)
    }

    /// Starting trust for a fresh entry in this relation.
    pub fn start_trust(self) -> f32 {
        match self {
            Relation::Ally => 70.0,
            Relation::TradePact => 60.0,
            Relation::Merge => 85.0,
            Relation::Truce => 40.0,
            Relation::Neutral => 50.0,
            Relation::Rival => 30.0,
            Relation::War => 10.0,
            Relation::Embargo => 20.0,
        }
    }

    /// Trust delta when a side *breaks* this relation by acting hostile
    /// under it. `None` when hostility is already legal (nothing to break).
    pub fn betrayal_cost(self) -> Option<f32> {
        match self {
            Relation::Ally => Some(45.0),
            Relation::TradePact => Some(35.0),
            Relation::Merge => Some(70.0),
            Relation::Truce => Some(30.0),
            Relation::Neutral => Some(10.0),
            _ => None,
        }
    }

    pub const ALL: [Relation; 8] = [
        Relation::Neutral,
        Relation::Ally,
        Relation::TradePact,
        Relation::Merge,
        Relation::Truce,
        Relation::Rival,
        Relation::War,
        Relation::Embargo,
    ];
}

/// Canonical (sorted) pair key so `a`/`b` order never matters.
pub fn pair_key(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relations_parse_and_round_trip() {
        for r in Relation::ALL {
            assert_eq!(Relation::parse(r.slug()), Some(r));
        }
        assert_eq!(Relation::parse("alliance"), Some(Relation::Ally));
        assert_eq!(Relation::parse("partner"), Some(Relation::TradePact));
        assert_eq!(Relation::parse("nope"), None);
        assert!(Relation::Ally.needs_agreement());
        assert!(Relation::War.allows_hostility());
        assert!(!Relation::Truce.allows_hostility());
        assert_eq!(Relation::Ally.betrayal_cost(), Some(45.0));
        assert_eq!(pair_key("c2", "c1"), ("c1".to_string(), "c2".to_string()));
    }
}
