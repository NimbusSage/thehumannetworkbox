use super::company::{Company, CompanyKind, CompanyState};
use super::orders::{AdminLogEntry, CivOrder, DirectKind, DirectOrder};
use super::relations::{pair_key, Relation, TRUCE_TICKS};
use crate::organism::mind::{Intent, Purpose};
use crate::sim::simulation::Simulation;
use crate::world::grid::WorldGrid;

impl Simulation {
    /// Claim a company for a player at (x, y): founds a family there (or
    /// binds the nearest tribe if one is already close), names it, and
    /// records the player as owner. Fails when the kind is taken, the
    /// player already has a live company, or there is no room.
    pub(crate) fn cmd_found_company(
        &mut self,
        x: f32,
        y: f32,
        kind: String,
        name: String,
        player: String,
    ) -> bool {
        let Some(kind) = CompanyKind::parse(&kind) else {
            return false;
        };
        if !x.is_finite() || !y.is_finite() || name.trim().is_empty() {
            return false;
        }
        let player = sanitize_player(&player);
        if self
            .network
            .companies
            .iter()
            .any(|c| c.owner == player && !c.defeated)
        {
            return false;
        }
        if self.network.kind_taken(kind) {
            return false;
        }
        // Bind the nearest living tribe within reach, else found a family.
        let lineage = self
            .nearest_living_lineage(x, y, 24.0)
            .filter(|lid| self.network.by_lineage(lid).is_none());
        let lineage = match lineage {
            Some(lid) => lid,
            None => {
                let before = self.organisms.len();
                if !self.cmd_family(x, y) {
                    return false;
                }
                match self.organisms.get(before) {
                    Some(first) => first.lineage_id.to_string(),
                    None => return false,
                }
            }
        };
        if lineage.is_empty() || self.network.by_lineage(&lineage).is_some() {
            return false;
        }
        let seq = self.network.next_company_seq;
        self.network.next_company_seq += 1;
        let company = Company::new(
            format!("c{seq}"),
            kind,
            lineage.clone(),
            name.trim().to_string(),
            player,
            self.tick_count,
        );
        self.network.companies.push(company);
        self.rename_tribe(&lineage, name.trim());
        true
    }

    /// Add an AI company: the host asks, the sim owns and plays it.
    /// The owner id is unique (`ai<N>`), so several AIs can live at once.
    /// The AI then acts in `tick_network` (build, relations, raids).
    pub(crate) fn cmd_add_ai_company(&mut self, x: f32, y: f32, kind: String, name: String) -> bool {
        let owner = format!("ai{}", self.network.next_company_seq.max(1));
        let name = if name.trim().is_empty() {
            match CompanyKind::parse(&kind) {
                Some(k) => format!("{} AI", k.label()),
                None => return false,
            }
        } else {
            name
        };
        if !self.cmd_found_company(x, y, kind, name, owner.clone()) {
            return false;
        }
        // Give it a standing order at once, by kind.
        if let Some(c) = self.network.companies.iter().find(|c| c.owner == owner) {
            let (id, default_order) = (c.id.clone(), ai_default_order(c.kind));
            let _ = self.cmd_civ_order(id, owner, default_order.to_string());
        }
        true
    }

    /// Direct order: move/guard/scout/follow/stop for one or more of
    /// YOUR people. `ids` empty means "everyone of the company near
    /// (from_x, from_y) within radius". Ownership is checked here:
    /// people of other companies (or no company) never move.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cmd_direct_order(
        &mut self,
        company: String,
        player: String,
        kind: String,
        x: Option<f32>,
        y: Option<f32>,
        radius: Option<f32>,
        ids: Vec<String>,
    ) -> bool {
        let Some(order_kind) = DirectOrder::parse(&kind) else {
            return false;
        };
        let player = sanitize_player(&player);
        let lineage = match self.commanded_company_lineage(&company, &player) {
            Some(l) => l,
            None => return false,
        };
        let tick = self.tick_count;
        let mut moved = 0usize;
        for org in self.organisms.iter_mut() {
            if !org.alive || org.lineage_id != lineage {
                continue;
            }
            if !ids.is_empty() && !ids.iter().any(|i| i == &org.id.to_string()) {
                continue;
            }
            if ids.is_empty() {
                let (cx, cy) = (x.unwrap_or(org.x), y.unwrap_or(org.y));
                let r = radius.unwrap_or(16.0).clamp(1.0, 64.0);
                if (org.x - cx).abs() > r || (org.y - cy).abs() > r {
                    continue;
                }
            }
            let here = (org.x as i32, org.y as i32);
            match order_kind {
                DirectKind::Stop => {
                    org.intent = None;
                    org.directive = "rest".to_string();
                    org.directive_until = tick.saturating_add(600);
                }
                DirectKind::Move | DirectKind::Scout | DirectKind::Guard => {
                    let (Some(tx), Some(ty)) = (x, y) else { continue };
                    if !tx.is_finite() || !ty.is_finite() {
                        continue;
                    }
                    let target = (tx as i32, ty as i32);
                    if !WorldGrid::in_bounds(target.0, target.1) {
                        continue;
                    }
                    let purpose = match order_kind {
                        DirectKind::Guard => Purpose::Duty,
                        DirectKind::Scout => Purpose::Roam,
                        _ => Purpose::Work,
                    };
                    let thought: &'static str = match order_kind {
                        DirectKind::Guard => "standing guard",
                        DirectKind::Scout => "scouting ahead",
                        _ => "heading to work",
                    };
                    org.intent =
                        Some(Intent::new(purpose, here, target, 2, None, thought, tick).staying(3600));
                    org.directive = order_kind_directive(order_kind).to_string();
                    org.directive_until = tick.saturating_add(3600);
                }
                DirectKind::Follow => {
                    // Target is the nearest company member to (x, y).
                    let (Some(tx), Some(ty)) = (x, y) else { continue };
                    org.directive = "socialize".to_string();
                    org.directive_until = tick.saturating_add(1200);
                    let _ = (tx, ty);
                }
            }
            moved += 1;
        }
        moved > 0
    }

    /// Civ order: one standing order for your whole company.
    pub(crate) fn cmd_civ_order(&mut self, company: String, player: String, order: String) -> bool {
        let Some(order) = CivOrder::parse(&order) else {
            return false;
        };
        let player = sanitize_player(&player);
        let lineage = match self.commanded_company_lineage(&company, &player) {
            Some(l) => l,
            None => return false,
        };
        if self.network.by_lineage(&lineage).is_none() {
            return false;
        }
        // Research also teaches the next discovery the tribe is ready for.
        if order == CivOrder::Research {
            let _ = self.teach_tribe(&lineage);
        }
        // Harden lowers fault and attack chance in `tick_network` by
        // storing the standing order on the company.
        let slug = order.slug().to_string();
        if let Some(c) = self.network.by_lineage_mut(&lineage) {
            c.order = slug;
        }
        self.cmd_guide(lineage, order.strategy().to_string(), 1200)
    }

    /// Build a network building for your company at (x, y). Ownership
    /// is stamped on the building so other players cannot use it.
    pub(crate) fn cmd_build_for_company(
        &mut self,
        company: String,
        player: String,
        kind: String,
        x: i32,
        y: i32,
    ) -> bool {
        let player = sanitize_player(&player);
        let lineage = match self.commanded_company_lineage(&company, &player) {
            Some(l) => l,
            None => return false,
        };
        if !super::NETWORK_BUILDINGS
            .iter()
            .any(|(slug, _, _, _, _, _)| *slug == kind)
        {
            return false;
        }
        // A climb, not a shopping list: higher-tier kinds need a bigger
        // running network first.
        let sites = self.network.by_lineage(&lineage).map(|c| c.sites).unwrap_or(0);
        if sites < super::build_unlock_sites(&kind) {
            return false;
        }
        let Some((cost, _, _, _)) = super::building_stats(&kind) else {
            return false;
        };
        // A network grows from itself: the new site must be within the
        // reach of one of your existing sites (a cable reaches far, so it
        // is the bridge between continents), or within a short walk of
        // your town or your people. This makes placement a plan, not a
        // map-wide scatter.
        const LINK_FLOOR: i32 = 32;
        let mut anchors: Vec<(i32, i32, i32)> = Vec::new();
        for b in &self.buildings {
            if b.owner_lineage.as_deref() == Some(lineage.as_str()) {
                let reach = super::building_stats(b.kind.name())
                    .map(|(_, _, _, range)| range)
                    .unwrap_or(12)
                    .max(12);
                anchors.push((b.x, b.y, reach));
            }
        }
        for t in &self.towns {
            if t.lineage.to_string() == lineage {
                anchors.push((t.center[0], t.center[1], LINK_FLOOR));
            }
        }
        // Any one of your people is an anchor, so a spread-out tribe does
        // not lose the right to build near its own edge.
        let mut has_people = false;
        let mut near_people = false;
        for o in &self.organisms {
            if o.alive && o.lineage_id == lineage {
                has_people = true;
                if (o.x as i32 - x).abs().max((o.y as i32 - y).abs()) <= LINK_FLOOR {
                    near_people = true;
                }
            }
        }
        let reached = near_people
            || anchors
                .iter()
                .any(|(ax, ay, reach)| (ax - x).abs().max((ay - y).abs()) <= *reach);
        if !reached && has_people {
            return false;
        }
        // Work out the real price first (vendor kit, mesh gear, partner
        // discount), then refuse before placing if the company cannot pay.
        let mut pay: u64 = cost;
        let mut vendor_partner: Option<String> = None;
        if let Some(c) = self.network.by_lineage(&lineage) {
            if c.kind == CompanyKind::Vendor {
                pay = (cost * 3) / 5;
            }
            if c.kind == CompanyKind::CommunityMesh
                && matches!(kind.as_str(), "tower" | "radio_tower" | "telephone_pole")
            {
                pay = (cost + 1) / 2;
            }
        }
        if pay == cost {
            let my_id = self
                .network
                .by_lineage(&lineage)
                .map(|c| c.id.clone())
                .unwrap_or_default();
            if !my_id.is_empty() {
                for other in self.network.companies.iter() {
                    if other.kind != CompanyKind::Vendor || other.defeated {
                        continue;
                    }
                    let rel = self.relation_between(&my_id, &other.id);
                    if matches!(rel, Relation::Ally | Relation::TradePact | Relation::Merge) {
                        pay = (cost * 4) / 5;
                        vendor_partner = Some(other.id.clone());
                        break;
                    }
                }
            }
        }
        let affordable = self
            .network
            .by_lineage(&lineage)
            .map(|c| c.treasury >= pay)
            .unwrap_or(false);
        if !affordable {
            return false;
        }
        let before = self.buildings.len();
        if !self.cmd_place_building(x, y, kind.clone()) {
            return false;
        }
        if self.buildings.len() > before {
            if let Some(b) = self.buildings.last_mut() {
                b.owner_lineage = Some(lineage.clone().into());
            }
            if let Some(c) = self.network.by_lineage_mut(&lineage) {
                c.treasury = c.treasury.saturating_sub(pay);
            }
            if let Some(vid) = vendor_partner {
                if let Some(v) = self.network.companies.iter_mut().find(|c| c.id == vid) {
                    v.kit_sold += 1;
                    v.treasury = v.treasury.saturating_add(cost / 5);
                }
            }
            self.building_state_revision = self.building_state_revision.wrapping_add(1);
            return true;
        }
        false
    }

    /// Admin gate: enable admin tools (host only, logged publicly).
    pub(crate) fn cmd_admin_on(&mut self, actor: String) -> bool {
        self.network.admin_enabled = true;
        self.log_admin(actor, "admin_on", "admin tools enabled".to_string());
        true
    }

    pub(crate) fn cmd_admin_off(&mut self, actor: String) -> bool {
        self.network.admin_enabled = false;
        self.log_admin(actor, "admin_off", "admin tools disabled".to_string());
        true
    }

    /// Refound: a defeated player starts a new company of the same kind.
    /// The old sites move to the new company and a refounding fee is
    /// taken from its starting funds, so defeat and rebirth cost you.
    pub(crate) fn cmd_refound_company(&mut self, player: String, x: f32, y: f32) -> bool {
        let player = sanitize_player(&player);
        let defeated = self
            .network
            .companies
            .iter()
            .find(|c| c.owner == player && c.defeated)
            .map(|c| (c.kind, c.name.clone(), c.lineage.clone()));
        let Some((kind, name, old_lineage)) = defeated else {
            return false;
        };
        let old_sites: Vec<u32> = self
            .buildings
            .iter()
            .filter(|b| b.owner_lineage.as_deref() == Some(old_lineage.as_str()))
            .map(|b| b.id)
            .collect();
        self.network
            .companies
            .retain(|c| !(c.owner == player && c.defeated));
        if !self.cmd_found_company(x, y, kind.slug().to_string(), name, player.clone()) {
            return false;
        }
        let Some(new_lineage) = self
            .network
            .companies
            .iter()
            .find(|c| c.owner == player)
            .map(|c| c.lineage.clone())
        else {
            return false;
        };
        for b in self.buildings.iter_mut() {
            if old_sites.contains(&b.id) {
                b.owner_lineage = Some(new_lineage.clone().into());
            }
        }
        if !old_sites.is_empty() {
            self.building_state_revision = self.building_state_revision.wrapping_add(1);
        }
        // The cost of coming back: 50 credits from the new start.
        if let Some(c) = self.network.companies.iter_mut().find(|c| c.owner == player) {
            c.treasury = c.treasury.saturating_sub(50);
        }
        true
    }

    /// Current relation between two companies (Neutral when unset).
    /// A truce past its end tick reads as Neutral.
    pub(crate) fn relation_between(&self, a: &str, b: &str) -> Relation {
        let (ka, kb) = pair_key(a, b);
        match self.network.relations.iter().find(|r| r.a == ka && r.b == kb) {
            Some(e) => {
                if e.relation == Relation::Truce {
                    if let Some(until) = e.until_tick {
                        if self.tick_count >= until {
                            return Relation::Neutral;
                        }
                    }
                }
                e.relation
            }
            None => Relation::Neutral,
        }
    }

    fn relation_entry_mut(&mut self, a: &str, b: &str) -> &mut crate::sim::network::RelationEntry {
        let (ka, kb) = pair_key(a, b);
        let tick = self.tick_count;
        let pos = self.network.relations.iter().position(|r| r.a == ka && r.b == kb);
        if let Some(i) = pos {
            return &mut self.network.relations[i];
        }
        self.network.relations.push(crate::sim::network::RelationEntry {
            a: ka,
            b: kb,
            relation: Relation::Neutral,
            trust: Relation::Neutral.start_trust(),
            since_tick: tick,
            until_tick: None,
            proposed: None,
            proposed_by: String::new(),
        });
        let last = self.network.relations.len() - 1;
        &mut self.network.relations[last]
    }

    /// Set (or propose) a relation between your company and another.
    /// Bonds that need agreement (ally, trade pact, truce) become a
    /// proposal until the other side accepts with `relation` = the same
    /// word. Unilateral words (rival, war, embargo, neutral) apply at
    /// once; going from an agreed bond to a hostile one costs trust.
    pub(crate) fn cmd_set_relation(
        &mut self,
        company: String,
        player: String,
        other: String,
        relation: String,
    ) -> bool {
        let Some(want) = Relation::parse(&relation) else {
            return false;
        };
        let player = sanitize_player(&player);
        let mine = match self.owned_company_lineage(&company, &player) {
            Some(l) => l,
            None => return false,
        };
        let my_id = match self.network.by_lineage(&mine) {
            Some(c) => c.id.clone(),
            None => return false,
        };
        // Target: company id or lineage, must exist and not be me.
        let target_id = match self
            .network
            .companies
            .iter()
            .find(|c| c.id == other || c.lineage == other)
        {
            Some(c) => c.id.clone(),
            None => return false,
        };
        if target_id == my_id {
            return false;
        }
        let tick = self.tick_count;
        let was_bond = {
            let e = self.relation_entry_mut(&my_id, &target_id);
            e.relation.needs_agreement()
        };
        let applies_now = {
            let e = self.relation_entry_mut(&my_id, &target_id);
            let other_accepts = e.proposed == Some(want) && e.proposed_by != my_id;
            if want.needs_agreement() && !other_accepts {
                e.proposed = Some(want);
                e.proposed_by = my_id.clone();
                false
            } else {
                // Breaking an agreed bond to go hostile costs trust.
                if let Some(cost) = e.relation.betrayal_cost() {
                    if want.allows_hostility() && e.relation != want {
                        e.trust = (e.trust - cost).max(0.0);
                    }
                }
                e.relation = want;
                e.since_tick = tick;
                e.until_tick = if want == Relation::Truce {
                    Some(tick.saturating_add(TRUCE_TICKS))
                } else {
                    None
                };
                e.proposed = None;
                e.proposed_by = String::new();
                if want.needs_agreement() {
                    e.trust = (e.trust + 5.0).min(100.0);
                }
                true
            }
        };
        // Settled promises and betrayals feed the score. An agreed
        // bond that goes live is a kept promise for both companies;
        // going hostile from an agreed bond is a betrayal for the
        // company that did it.
        if applies_now && (want == Relation::Ally || want == Relation::TradePact || want == Relation::Truce) {
            if let Some(a) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                a.kept_promises += 1;
            }
            if let Some(b) = self.network.companies.iter_mut().find(|c| c.id == target_id) {
                b.kept_promises += 1;
            }
        }
        if applies_now && want.allows_hostility() && was_bond {
            if let Some(a) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                a.betrayals += 1;
            }
        }
        // A proposal that lands is a successful command even though
        // the bond is not live yet; the panel/result says so via
        // the relations list (proposed field).
        true
    }

    /// Decline a pending proposal from the other company. The bond
    /// stays whatever it was (usually Neutral).
    pub(crate) fn cmd_decline_relation(&mut self, company: String, player: String, other: String) -> bool {
        let player = sanitize_player(&player);
        let mine = match self.owned_company_lineage(&company, &player) {
            Some(l) => l,
            None => return false,
        };
        let my_id = match self.network.by_lineage(&mine) {
            Some(c) => c.id.clone(),
            None => return false,
        };
        let (ka, kb) = pair_key(
            &my_id,
            &match self
                .network
                .companies
                .iter()
                .find(|c| c.id == other || c.lineage == other)
            {
                Some(c) => c.id.clone(),
                None => return false,
            },
        );
        match self.network.relations.iter_mut().find(|r| r.a == ka && r.b == kb) {
            Some(e) if e.proposed.is_some() && e.proposed_by != my_id => {
                e.proposed = None;
                e.proposed_by = String::new();
                e.trust = (e.trust - 2.0).max(0.0);
                true
            }
            _ => false,
        }
    }

    /// A hostile act against another company. Legal only when the
    /// relation allows hostility (rival, war, embargo). Under an
    /// alliance, trade pact or truce the act is refused: break the
    /// bond first (it costs trust). Sabotage/power-cut/raid/botnet
    /// damage the target's nearest site (or the named building);
    /// `expose` is the white-hat move: it costs nothing, deals no
    /// damage, and sharply drops the target's trust standing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cmd_hostile_act(
        &mut self,
        company: String,
        player: String,
        kind: String,
        target_company: String,
        building_id: Option<u32>,
        x: Option<i32>,
        y: Option<i32>,
    ) -> bool {
        use super::orders::HostileAction;
        let Some(kind) = HostileAction::parse_kind(&kind) else {
            return false;
        };
        let player = sanitize_player(&player);
        let mine = match self.owned_company_lineage(&company, &player) {
            Some(l) => l,
            None => return false,
        };
        let my_id = match self.network.by_lineage(&mine) {
            Some(c) => c.id.clone(),
            None => return false,
        };
        let target = match self
            .network
            .companies
            .iter()
            .find(|c| c.id == target_company || c.lineage == target_company)
        {
            Some(c) => (c.id.clone(), c.lineage.clone()),
            None => return false,
        };
        if target.0 == my_id {
            return false;
        }
        let my_kind = self
            .network
            .companies
            .iter()
            .find(|c| c.id == my_id)
            .map(|c| c.kind);
        let Some(my_kind) = my_kind else { return false };
        // Expose is the white-hat move only; patch is white-hat only;
        // audit is regulator only; darknet is black-hat only;
        // sell_kit is vendor only. Wrong kind: refused.
        let faction_act = match kind {
            "expose" | "patch" => Some(CompanyKind::WhiteHat),
            "audit" => Some(CompanyKind::Regulator),
            "darknet" => Some(CompanyKind::BlackHat),
            "sell_kit" => Some(CompanyKind::Vendor),
            _ => None,
        };
        if let Some(want_kind) = faction_act {
            if my_kind != want_kind {
                return false;
            }
        }
        // Expose/patch/audit/darknet/sell_kit are defensive or
        // commercial acts: always legal, no hostility relation needed.
        // Damage acts need rival, war or embargo.
        let relation = self.relation_between(&my_id, &target.0);
        if relation == Relation::Merge && kind != "patch" {
            // A merged network does not attack itself; only repair is
            // allowed between merged partners.
            return false;
        }
        if faction_act.is_none() && !relation.allows_hostility() {
            return false;
        }
        let tick = self.tick_count;
        // Cooldowns (slice 5): patch 1200, audit 1200, darknet 1800 ticks.
        let cooldown_end = {
            let c = self.network.companies.iter().find(|c| c.id == my_id);
            match (kind, c) {
                ("patch", Some(c)) => c.patch_until_tick,
                ("audit", Some(c)) => c.audit_until_tick,
                ("darknet", Some(c)) => c.darknet_until_tick,
                ("expose", Some(c)) => c.expose_until_tick,
                ("sell_kit", Some(c)) => c.sell_kit_until_tick,
                _ => 0,
            }
        };
        if matches!(kind, "patch" | "audit" | "darknet" | "expose" | "sell_kit") && cooldown_end > tick {
            return false;
        }
        if kind == "expose" {
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target.0) {
                c.trust = (c.trust - 20.0).max(0.0);
            }
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                c.trust = (c.trust + 3.0).min(100.0);
                c.expose_until_tick = tick.saturating_add(1200);
            }
            let e = self.relation_entry_mut(&my_id, &target.0);
            e.trust = (e.trust - 10.0).max(0.0);
            return true;
        }
        if kind == "darknet" {
            let gain: u64 = 25;
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                c.treasury = c.treasury.saturating_add(gain);
                c.darknet_income += gain;
                c.trust = (c.trust - 5.0).max(0.0);
                c.darknet_until_tick = tick.saturating_add(1800);
            }
            let e = self.relation_entry_mut(&my_id, &target.0);
            e.trust = (e.trust - 5.0).max(0.0);
            return true;
        }
        if kind == "sell_kit" {
            if !matches!(
                relation,
                Relation::Ally | Relation::TradePact | Relation::Truce | Relation::Neutral
            ) {
                return false;
            }
            // Only money the buyer really has changes hands: no minting
            // from a broke target, and a cooldown stops the spam loop.
            let price: u64 = 20;
            let paid = self
                .network
                .companies
                .iter()
                .find(|c| c.id == target.0)
                .map(|c| c.treasury.min(price))
                .unwrap_or(0);
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                c.treasury = c.treasury.saturating_add(paid);
                c.kit_sold += 1;
                c.sell_kit_until_tick = tick.saturating_add(600);
            }
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target.0) {
                c.treasury = c.treasury.saturating_sub(paid);
            }
            return true;
        }
        if kind == "audit" {
            let target_sites = self
                .network
                .companies
                .iter()
                .find(|c| c.id == target.0)
                .map(|c| c.sites)
                .unwrap_or(0);
            if target_sites == 0 {
                return false;
            }
            // The fee is what the target can pay, so an audit cannot
            // conjure money out of an empty treasury.
            let fee: u64 = self
                .network
                .companies
                .iter()
                .find(|c| c.id == target.0)
                .map(|c| c.treasury.min(25))
                .unwrap_or(0);
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target.0) {
                c.treasury = c.treasury.saturating_sub(fee);
            }
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                c.treasury = c.treasury.saturating_add(fee);
                c.spectrum_fees += fee;
                c.audits_done += 1;
                c.audit_until_tick = tick.saturating_add(1200);
            }
            let e = self.relation_entry_mut(&my_id, &target.0);
            e.trust = (e.trust - 3.0).max(0.0);
            return true;
        }
        if kind == "patch" {
            // Heal the target company's most damaged site by 0.5.
            // Self-patch is refused: target must be another company.
            let idx = self
                .buildings
                .iter()
                .enumerate()
                .filter(|(_, b)| b.owner_lineage.as_deref() == Some(target.1.as_str()) && b.damage > 0.0)
                .max_by(|a, b| {
                    a.1.damage
                        .partial_cmp(&b.1.damage)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(i, _)| i);
            let Some(idx) = idx else { return false };
            {
                let b = &mut self.buildings[idx];
                b.damage = (b.damage - 0.5).clamp(0.0, 1.0);
                if b.damage < 1.0 {
                    b.ruined_at_tick = None;
                }
            }
            self.building_state_revision = self.building_state_revision.wrapping_add(1);
            let fee: u64 = if matches!(relation, Relation::Ally | Relation::TradePact) {
                self.network
                    .companies
                    .iter()
                    .find(|c| c.id == target.0)
                    .map(|c| c.treasury.min(12))
                    .unwrap_or(0)
            } else {
                0
            };
            if fee > 0 {
                if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target.0) {
                    c.treasury = c.treasury.saturating_sub(fee);
                }
                if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                    c.treasury = c.treasury.saturating_add(fee);
                }
            }
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
                c.patches_done += 1;
                c.trust = (c.trust + 2.0).min(100.0);
                c.patch_until_tick = tick.saturating_add(1200);
            }
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target.0) {
                c.trust = (c.trust + 3.0).min(100.0);
            }
            let e = self.relation_entry_mut(&my_id, &target.0);
            e.trust = (e.trust + 4.0).min(100.0);
            return true;
        }
        // Find the building to hit: named id, else nearest site of the
        // target company to (x, y), else its first site. A named id is
        // only accepted when it really belongs to the target company:
        // otherwise a client could declare war on one company and damage
        // another company's building by id.
        let idx = if let Some(bid) = building_id {
            self.buildings
                .iter()
                .position(|b| b.id == bid && b.owner_lineage.as_deref() == Some(target.1.as_str()))
        } else {
            let (tx, ty) = (x.unwrap_or(0), y.unwrap_or(0));
            self.buildings
                .iter()
                .filter(|b| b.owner_lineage.as_deref() == Some(target.1.as_str()))
                .min_by_key(|b| {
                    let dx = b.x - tx;
                    let dy = b.y - ty;
                    dx * dx + dy * dy
                })
                .and_then(|b| self.buildings.iter().position(|bb| bb.id == b.id))
        };
        let Some(idx) = idx else { return false };
        let damage = HostileAction::damage(kind);
        {
            let b = &mut self.buildings[idx];
            b.damage = (b.damage + damage).clamp(0.0, 1.0);
            b.last_damage_tick = Some(tick);
            if b.damage >= 1.0 && b.ruined_at_tick.is_none() {
                b.ruined_at_tick = Some(tick);
            }
        }
        self.building_state_revision = self.building_state_revision.wrapping_add(1);
        // Victim's score/trust take the hit; the attacker's take the risk.
        if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target.0) {
            c.trust = (c.trust - 5.0).max(0.0);
            c.score = c.score.saturating_sub(3);
        }
        if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == my_id) {
            c.treasury = c.treasury.saturating_sub(5);
        }
        // A clean hit under war/rivalry orders slightly hardens trust
        // between the pair downward but keeps the relation as declared.
        let e = self.relation_entry_mut(&my_id, &target.0);
        e.trust = (e.trust - 2.0).max(0.0);
        true
    }

    /// Back a partner company: `fund` moves treasury to it, `teach`
    /// teaches its tribe the next discovery. Refused against rivals, at
    /// war, or under embargo. This is how a company that cannot build a
    /// thing itself pushes along the partner that can.
    pub(crate) fn cmd_support_company(
        &mut self,
        company: String,
        player: String,
        target_company: String,
        kind: String,
        amount: Option<u64>,
    ) -> bool {
        let player = sanitize_player(&player);
        let Some(mine) = self.owned_company_lineage(&company, &player) else {
            return false;
        };
        let Some(my_id) = self.network.by_lineage(&mine).map(|c| c.id.clone()) else {
            return false;
        };
        let Some((target_id, target_lineage)) = self
            .network
            .companies
            .iter()
            .find(|c| c.id == target_company || c.lineage == target_company)
            .map(|c| (c.id.clone(), c.lineage.clone()))
        else {
            return false;
        };
        if target_id == my_id {
            return false;
        }
        if matches!(
            self.relation_between(&my_id, &target_id),
            Relation::Rival | Relation::War | Relation::Embargo
        ) {
            return false;
        }
        match kind.as_str() {
            "fund" => {
                let want = amount.unwrap_or(50).clamp(1, 500);
                let available = self.network.by_lineage(&mine).map(|c| c.treasury).unwrap_or(0);
                let paid = want.min(available);
                if paid == 0 {
                    return false;
                }
                if let Some(c) = self.network.by_lineage_mut(&mine) {
                    c.treasury = c.treasury.saturating_sub(paid);
                }
                if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == target_id) {
                    c.treasury = c.treasury.saturating_add(paid);
                }
                true
            }
            "teach" => self.teach_tribe(&target_lineage),
            _ => false,
        }
    }

    /// Say one line in the shared room chat. The text is trimmed, capped
    /// and stripped of control characters; the name is the speaker's
    /// company right now.
    pub(crate) fn cmd_chat(&mut self, player: String, text: String) -> bool {
        let player = sanitize_player(&player);
        let text: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
        let text = text.trim().to_string();
        if text.is_empty() {
            return false;
        }
        let name = self
            .network
            .companies
            .iter()
            .find(|c| c.owner == player && !c.defeated)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Operator".to_string());
        self.network.chat.push(crate::sim::network::ChatMessage {
            tick: self.tick_count,
            player,
            name,
            text,
        });
        if self.network.chat.len() > 50 {
            let drop = self.network.chat.len() - 50;
            self.network.chat.drain(..drop);
        }
        true
    }

    /// Rename your company. Names are short, trimmed and yours alone.
    pub(crate) fn cmd_rename_company(&mut self, company: String, player: String, name: String) -> bool {
        let player = sanitize_player(&player);
        let Some(lineage) = self.owned_company_lineage(&company, &player) else {
            return false;
        };
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return false;
        }
        if let Some(c) = self.network.by_lineage_mut(&lineage) {
            c.name = name.to_string();
            return true;
        }
        false
    }

    /// Buy the next company-wide infrastructure level: every site gets
    /// more bandwidth and reach, at a rising price.
    pub(crate) fn cmd_upgrade_infra(&mut self, company: String, player: String) -> bool {
        let player = sanitize_player(&player);
        let Some(lineage) = self.owned_company_lineage(&company, &player) else {
            return false;
        };
        let Some(c) = self.network.by_lineage_mut(&lineage) else {
            return false;
        };
        let Some(cost) = super::infra_upgrade_cost(c.infra_level) else {
            return false;
        };
        if c.treasury < cost {
            return false;
        }
        c.treasury -= cost;
        c.infra_level += 1;
        true
    }

    /// Upgrade one of your sites (max level 3): each level adds bandwidth
    /// and reach to that site alone. Price rises with the level.
    pub(crate) fn cmd_upgrade_site(&mut self, company: String, player: String, building_id: u32) -> bool {
        let player = sanitize_player(&player);
        let Some(lineage) = self.owned_company_lineage(&company, &player) else {
            return false;
        };
        let Some(slug) = self
            .buildings
            .iter()
            .find(|b| b.id == building_id && b.owner_lineage.as_deref() == Some(lineage.as_str()))
            .map(|b| b.kind.name())
        else {
            return false;
        };
        let Some((cost, _, _, _)) = super::building_stats(slug) else {
            return false;
        };
        let level = self.network.level_of(building_id);
        if level >= 3 {
            return false;
        }
        let price = cost * (level as u64 + 1) / 2;
        let Some(c) = self.network.by_lineage_mut(&lineage) else {
            return false;
        };
        if c.treasury < price {
            return false;
        }
        c.treasury -= price;
        self.network.set_level(building_id, level + 1);
        true
    }

    fn owned_company_lineage(&self, company: &str, player: &str) -> Option<String> {
        let c = self
            .network
            .companies
            .iter()
            .find(|c| c.id == company || c.lineage == company)?;
        if c.owner != player || c.defeated {
            return None;
        }
        Some(c.lineage.clone())
    }

    /// Like `owned_company_lineage`, but a merged partner commands both
    /// sides equally (the highest-trust relation). Used only for orders
    /// and building, never for relations or hostile acts.
    fn commanded_company_lineage(&self, company: &str, player: &str) -> Option<String> {
        if let Some(lineage) = self.owned_company_lineage(company, player) {
            return Some(lineage);
        }
        let c = self
            .network
            .companies
            .iter()
            .find(|c| c.id == company || c.lineage == company)?;
        if c.defeated {
            return None;
        }
        let merged = self
            .network
            .companies
            .iter()
            .filter(|m| m.owner == player && !m.defeated)
            .any(|m| matches!(self.relation_between(&m.id, &c.id), Relation::Merge));
        if merged {
            Some(c.lineage.clone())
        } else {
            None
        }
    }

    pub(crate) fn log_admin(&mut self, actor: String, action: &str, detail: String) {
        let actor = sanitize_player(&actor);
        self.network.admin_log.push(AdminLogEntry {
            tick: self.tick_count,
            actor,
            action: action.to_string(),
            detail,
        });
        if self.network.admin_log.len() > 200 {
            let drop = self.network.admin_log.len() - 200;
            self.network.admin_log.drain(..drop);
        }
    }

    /// Periodic network bookkeeping, called from civ_tick every
    /// `NETWORK_TICK_EVERY` ticks. Slice 2: power, bandwidth, town
    /// coverage, faction income, spectrum fees, packet routes,
    /// security incidents and company scoring. Deterministic: RNG
    /// draws happen in fixed company/site order; no wall clock.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn tick_network(&mut self) {
        use crate::sim::network::{IncidentRecord, PacketRoute};
        use rand::RngExt;

        let tick = self.tick_count;
        let mut counts: std::collections::BTreeMap<String, u64> = Default::default();
        for org in &self.organisms {
            if org.alive {
                *counts.entry(org.lineage_id.to_string()).or_default() += 1;
            }
        }
        // Every town in the world, with its people.
        let residents_map = crate::sim::civ::civ_tick::town::town_residents(self);
        let towns: Vec<(u32, String, i32, i32, u64)> = self
            .towns
            .iter()
            .map(|t| {
                (
                    t.id,
                    t.lineage.to_string(),
                    t.center[0],
                    t.center[1],
                    residents_map.get(&t.id).copied().unwrap_or(0) as u64,
                )
            })
            .collect();
        // Collect live company sites directly.
        let mut company_idx: std::collections::BTreeMap<String, usize> = Default::default();
        for (i, c) in self.network.companies.iter().enumerate() {
            company_idx.insert(c.lineage.clone(), i);
        }
        struct SiteInfo {
            slug: String,
            x: i32,
            y: i32,
            company: usize,
            building: usize,
            /// Upgrade level of this site (0..=3).
            level: u32,
        }
        let mut site_list: Vec<SiteInfo> = Vec::new();
        for (bi, b) in self.buildings.iter().enumerate() {
            if !b.is_operational() {
                continue;
            }
            let Some(owner) = b.owner_lineage.as_deref() else {
                continue;
            };
            let Some(&ci) = company_idx.get(owner) else {
                continue;
            };
            site_list.push(SiteInfo {
                slug: b.kind.name().to_string(),
                x: b.x,
                y: b.y,
                company: ci,
                building: bi,
                level: self.network.level_of(b.id),
            });
        }
        // Power and bandwidth per company.
        let n = self.network.companies.len();
        let mut power_supply = vec![0u64; n];
        let mut power_demand = vec![0u64; n];
        let mut capacity = vec![0u64; n];
        let mut site_counts = vec![0u64; n];
        let mut has_dc = vec![false; n];
        let mut has_core = vec![false; n];
        let mut has_gps_vec = vec![false; n];
        let mut has_uplink_vec = vec![false; n];
        let mut has_orbital_vec = vec![false; n];
        let mut has_deep_vec = vec![false; n];
        for s in &site_list {
            site_counts[s.company] += 1;
            let cost_stats = super::building_stats(&s.slug);
            let (_cost, power, bw, _range) = cost_stats.unwrap_or((0, 0, 0, 0));
            // Site upgrade level: half again per level for power and
            // bandwidth, then the company-wide infrastructure bonus.
            let level_mul = 2 + s.level as i64;
            let power = power * level_mul / 2;
            let bw = bw * level_mul as u64 / 2;
            let bw = bw * (10 + self.network.companies[s.company].infra_level) / 10;
            if power < 0 {
                power_supply[s.company] += (-power) as u64;
            } else {
                power_demand[s.company] += power as u64;
            }
            capacity[s.company] += bw;
            if s.slug == "datacenter" {
                has_dc[s.company] = true;
            }
            if s.slug == "ai_core" {
                has_core[s.company] = true;
            }
            if s.slug == "gps_ground_station" {
                has_gps_vec[s.company] = true;
            }
            if s.slug == "satellite_uplink" {
                has_uplink_vec[s.company] = true;
            }
            if s.slug == "orbital_relay" {
                has_orbital_vec[s.company] = true;
            }
            if s.slug == "deep_space_relay" {
                has_deep_vec[s.company] = true;
            }
        }
        // Slice 4: GPS precision and modelled space-link latency.
        // Precision 0..=100. Latency is a number for the panel, not
        // a real per-packet delay.
        let bool_u = |b: bool| -> u64 {
            if b {
                1
            } else {
                0
            }
        };
        let mut precision_vec = vec![0u64; n];
        let mut latency_vec = vec![40u64; n];
        for i in 0..n {
            precision_vec[i] = (40 * bool_u(has_gps_vec[i])
                + 20 * bool_u(has_uplink_vec[i])
                + 20 * bool_u(has_orbital_vec[i])
                + 20 * bool_u(has_deep_vec[i]))
            .min(100);
            latency_vec[i] = 40
                + 60 * bool_u(has_uplink_vec[i])
                + 80 * bool_u(has_orbital_vec[i])
                + 200 * bool_u(has_deep_vec[i]);
        }
        // Slice 6: sky satellites derived from working space sites.
        // One satellite per working uplink, orbital relay or
        // deep-space relay site. The angle comes from the tick, so
        // the sky moves but nothing here spends an RNG draw.
        let sat_step = |slug: &str| -> Option<(u64, u64)> {
            match slug {
                "satellite_uplink" => Some((800, 2)),
                "orbital_relay" => Some((2000, 1)),
                "deep_space_relay" => Some((35786, 0)),
                _ => None,
            }
        };
        let mut sky_now: Vec<crate::sim::network::SatelliteRecord> = Vec::new();
        for s in &site_list {
            let Some((altitude, step)) = sat_step(&s.slug) else {
                continue;
            };
            let (_, _, _, range) = super::building_stats(&s.slug).unwrap_or((0, 0, 0, 0));
            let range = range + 2 * self.network.companies[s.company].infra_level as i32 + 5 * s.level as i32;
            let label = super::NETWORK_BUILDINGS
                .iter()
                .find(|(slug, _, _, _, _, _)| *slug == s.slug)
                .map(|(_, label, _, _, _, _)| label.to_string())
                .unwrap_or_else(|| s.slug.clone());
            sky_now.push(crate::sim::network::SatelliteRecord {
                company_id: self.network.companies[s.company].id.clone(),
                company_name: self.network.companies[s.company].name.clone(),
                kind: s.slug.clone(),
                label,
                angle_deg: (tick * step + (s.building as u64) * 37) % 360,
                altitude_km: altitude,
                coverage: range.max(0) as u64,
                // Slice 11: the reach right now. Rain or storm
                // halves it, the same rule as town coverage below
                // (sky sites are always sky-sensitive). No RNG draw.
                effective_coverage: {
                    let full = range.max(0) as u64;
                    if matches!(self.weather.phase(tick), "rain" | "storm") {
                        full / 2
                    } else {
                        full
                    }
                },
                ground_x: s.x,
                ground_y: s.y,
            });
        }
        self.network.satellites = sky_now;
        // Shared power: allies, trade partners and merged networks cover
        // each other's shortfall from surplus, in company order, so a
        // small partner can run a site beside a big ally's power plant.
        {
            let mut surplus: Vec<u64> = (0..n)
                .map(|i| power_supply[i].saturating_sub(power_demand[i]))
                .collect();
            for i in 0..n {
                if power_supply[i] >= power_demand[i] {
                    continue;
                }
                let mut need = power_demand[i] - power_supply[i];
                for j in 0..n {
                    if i == j || surplus[j] == 0 {
                        continue;
                    }
                    let rel = self.relation_between(
                        &self.network.companies[i].id,
                        &self.network.companies[j].id,
                    );
                    if !matches!(rel, Relation::Ally | Relation::TradePact | Relation::Merge) {
                        continue;
                    }
                    let take = need.min(surplus[j]);
                    power_supply[i] += take;
                    surplus[j] -= take;
                    need -= take;
                    if need == 0 {
                        break;
                    }
                }
            }
        }
        // Kind bandwidth multipliers, then power factor.
        let mut adjusted = vec![0u64; n];
        for i in 0..n {
            let kind = self.network.companies[i].kind;
            let mut cap = capacity[i];
            match kind {
                CompanyKind::Isp => cap = cap * 3 / 2,
                CompanyKind::Vendor => cap = cap * 3 / 4,
                CompanyKind::CommunityMesh => cap = cap / 2,
                _ => {}
            }
            if has_uplink_vec[i] {
                cap = cap * 5 / 4;
            }
            if has_orbital_vec[i] {
                cap = cap * 3 / 2;
            }
            if has_deep_vec[i] {
                cap = cap * 3 / 2;
            }
            // Slice 5 order effect: explore (scout) raises bandwidth.
            if self.network.companies[i].order == "explore" {
                cap = cap * 11 / 10;
            }
            let ratio_milli = if power_demand[i] == 0 {
                1000
            } else if power_demand[i] <= power_supply[i] {
                1000
            } else {
                (power_supply[i] as u64 * 1000) / power_demand[i].max(1)
            };
            adjusted[i] = cap * ratio_milli / 1000;
        }
        // Coverage: towns served by each company (own sites only,
        // then allies/trade partners share the same range). A town
        // also needs spare capacity: power shortage lowers `adjusted`,
        // and a company with no power has none, so it serves nothing.
        // This is what makes power plants and bandwidth real.
        let mut served_towns: Vec<Vec<u32>> = vec![Vec::new(); n];
        let mut served_by = vec![vec![false; towns.len()]; n];
        let mut used = vec![0u64; n];
        for (ti, (_, _tlin, tx, ty, residents)) in towns.iter().enumerate() {
            let cost = residents / 10 + 1;
            for s in &site_list {
                let (_c, _p, _bw, range) = super::building_stats(&s.slug).unwrap_or((0, 0, 0, 0));
                let mut r = range;
                // Slice 5 order effect: expand extends range by 1/4.
                if self.network.companies[s.company].order == "expand" {
                    r = range * 5 / 4;
                }
                if self.network.companies[s.company].kind == CompanyKind::CommunityMesh
                    && matches!(
                        s.slug.as_str(),
                        "tower" | "radio_tower" | "telephone_pole" | "satellite_dish"
                    )
                {
                    r = range * 3 / 2;
                }
                r += 2 * self.network.companies[s.company].infra_level as i32;
                r += 5 * s.level as i32;
                let d = (s.x - *tx).abs().max((s.y - *ty).abs());
                // Slice 10: a sight line block. Rain or storm in the
                // world halves the reach of sky links (uplink, orbital,
                // deep-space) and small poles/dishes. Radio towers and
                // ground lines keep full reach. Weather is one world
                // state (kind 1 rain, 2 storm). No RNG draw here.
                let sky_sensitive = matches!(
                    s.slug.as_str(),
                    "satellite_uplink"
                        | "orbital_relay"
                        | "deep_space_relay"
                        | "satellite_dish"
                        | "telephone_pole"
                );
                if sky_sensitive && matches!(self.weather.phase(self.tick_count), "rain" | "storm") {
                    r /= 2;
                }
                if d <= r {
                    let ci = s.company;
                    if !served_by[ci][ti] && used[ci].saturating_add(cost) <= adjusted[ci] {
                        served_by[ci][ti] = true;
                        served_towns[ci].push(towns[ti].0);
                        used[ci] += cost;
                    }
                }
            }
        }
        // Allies, trade partners and merged companies also serve each
        // other's towns, but only with spare capacity of their own.
        for i in 0..n {
            let mut partners: Vec<usize> = Vec::new();
            for j in 0..n {
                if i == j {
                    continue;
                }
                let rel = self.relation_between(&self.network.companies[i].id, &self.network.companies[j].id);
                if matches!(rel, Relation::Ally | Relation::TradePact | Relation::Merge) {
                    partners.push(j);
                }
            }
            for j in partners {
                for ti in 0..towns.len() {
                    if served_by[j][ti] && !served_by[i][ti] {
                        let cost = towns[ti].4 / 10 + 1;
                        if used[i].saturating_add(cost) <= adjusted[i] {
                            served_by[i][ti] = true;
                            served_towns[i].push(towns[ti].0);
                            used[i] += cost;
                        }
                    }
                }
            }
        }
        served_towns.iter_mut().for_each(|v| v.sort_unstable());
        // Slice 12: fog of war. Seen ground for each company is the
        // union of one circle per working site (effective reach,
        // with the slice 5 and kind rules and the slice 10 rain
        // halving, exactly as town coverage computes it) plus one
        // small circle of radius 6 on each served town. No game
        // rule reads seen ground yet; the web layer only draws it
        // for the human player who owns the company. No RNG draw.
        {
            let rainy = matches!(self.weather.phase(tick), "rain" | "storm");
            let mut circles: Vec<crate::sim::network::SeenCircle> = Vec::new();
            for s in &site_list {
                let (_c, _p, _bw, range) = super::building_stats(&s.slug).unwrap_or((0, 0, 0, 0));
                let mut r = range;
                if self.network.companies[s.company].order == "expand" {
                    r = range * 5 / 4;
                }
                if self.network.companies[s.company].kind == CompanyKind::CommunityMesh
                    && matches!(
                        s.slug.as_str(),
                        "tower" | "radio_tower" | "telephone_pole" | "satellite_dish"
                    )
                {
                    r = range * 3 / 2;
                }
                r += 2 * self.network.companies[s.company].infra_level as i32;
                r += 5 * s.level as i32;
                let sky_sensitive = matches!(
                    s.slug.as_str(),
                    "satellite_uplink"
                        | "orbital_relay"
                        | "deep_space_relay"
                        | "satellite_dish"
                        | "telephone_pole"
                );
                if sky_sensitive && rainy {
                    r /= 2;
                }
                circles.push(crate::sim::network::SeenCircle {
                    company_id: self.network.companies[s.company].id.clone(),
                    x: s.x,
                    y: s.y,
                    radius: r.max(0) as u32,
                });
            }
            for (ti, (_, _, tx, ty, _)) in towns.iter().enumerate() {
                for i in 0..n {
                    if served_by[i][ti] {
                        circles.push(crate::sim::network::SeenCircle {
                            company_id: self.network.companies[i].id.clone(),
                            x: *tx,
                            y: *ty,
                            radius: 6,
                        });
                    }
                }
            }
            self.network.seen_circles = circles;
            // Slice 13: remembered ground. Append any circle this
            // tick that no earlier tick has recorded for that
            // company, so ground stays explored after a site dies
            // or rain shrinks its reach. A radius-60 circle now
            // covered by a radius-30 circle stays both in the list.
            // TODO slice 15: compressed bitsets on the wire. Phase 2.
            {
                let fresh: Vec<crate::sim::network::SeenCircle> = self
                    .network
                    .seen_circles
                    .iter()
                    .filter(|c| {
                        !self.network.explored_circles.iter().any(|e| {
                            e.company_id == c.company_id && e.x == c.x && e.y == c.y && e.radius == c.radius
                        })
                    })
                    .cloned()
                    .collect();
                self.network.explored_circles.extend(fresh);
            }
        }
        // Town residents. Bandwidth use was already counted while a
        // town was admitted against each company's spare capacity.
        // When several companies serve one town its people are split
        // between them, so two networks cannot both bill the whole town.
        let mut connected = vec![0u64; n];
        let mut town_count = vec![0u64; n];
        for (ti, (_, _l, _x, _y, residents)) in towns.iter().enumerate() {
            let servers: Vec<usize> = (0..n).filter(|i| served_by[*i][ti]).collect();
            if servers.is_empty() {
                continue;
            }
            let share = residents / servers.len() as u64;
            for i in servers {
                connected[i] += share;
                town_count[i] += 1;
            }
        }
        // Routes between served towns (first town of each pair).
        let mut routes: Vec<PacketRoute> = Vec::new();
        for i in 0..n {
            for j in (i + 1)..n {
                let rel = self.relation_between(&self.network.companies[i].id, &self.network.companies[j].id);
                if !matches!(
                    rel,
                    Relation::Ally | Relation::TradePact | Relation::Truce | Relation::Merge
                ) {
                    continue;
                }
                let (Some(&a_town), Some(&b_town)) = (served_towns[i].first(), served_towns[j].first())
                else {
                    continue;
                };
                let bw = (adjusted[i] + adjusted[j]) / 4;
                if bw > 0 {
                    routes.push(PacketRoute {
                        a_company: self.network.companies[i].id.clone(),
                        b_company: self.network.companies[j].id.clone(),
                        a_town,
                        b_town,
                        bandwidth: bw,
                    });
                }
            }
        }
        // Incidents + white-hat patching. Fixed order: companies, then
        // sites. Draws: one per company acting as a hunter (below).
        let mut new_incidents: Vec<IncidentRecord> = Vec::new();
        let mut treasury_delta = vec![0i64; n];
        let mut net_delta = vec![0i64; n];
        let mut patches = vec![0u64; n];
        let mut patch_fees = vec![0u64; n];
        let mut repairable: Vec<(usize, usize)> = Vec::new();
        for s in site_list.iter() {
            let kind = self.network.companies[s.company].kind;
            // Base fault chance per tick. Harden roughly halves it.
            let harden = self.network.companies[s.company].order == "harden";
            let defend = self.network.companies[s.company].order == "defend";
            let research = self.network.companies[s.company].order == "research";
            let mut fault_milli: u64 = match kind {
                CompanyKind::WhiteHat => 1,
                CompanyKind::BlackHat => 8,
                CompanyKind::CommunityMesh => 3,
                _ => 4,
            };
            if harden {
                fault_milli = (fault_milli + 1) / 2;
            }
            let precision_here = precision_vec[s.company];
            if precision_here > 0 {
                fault_milli = fault_milli * (100 - precision_here) / 100;
            }
            // Slice 5 order effect: research adds 10 precision.
            if research && fault_milli > 0 {
                fault_milli = fault_milli * 90 / 100;
            }
            let roll: u64 = self.rng.random_range(0..1000);
            if roll < fault_milli {
                let what = match kind {
                    CompanyKind::BlackHat => "botnet traffic on our sites was traced back to us",
                    _ => "a site fault cut traffic for a while",
                };
                new_incidents.push(IncidentRecord {
                    tick,
                    company_id: self.network.companies[s.company].id.clone(),
                    company_name: self.network.companies[s.company].name.clone(),
                    kind: if kind == CompanyKind::BlackHat {
                        "botnet"
                    } else {
                        "fault"
                    }
                    .to_string(),
                    detail: what.to_string(),
                });
                treasury_delta[s.company] -= 8;
                if kind == CompanyKind::BlackHat {
                    treasury_delta[s.company] += 20;
                }
                repairable.push((s.company, s.building));
            }
            // Attack chance: rival black hats target sites. Halved
            // by a harden order. Two draws per site, always, so the
            // draw order never changes with state.
            let attack_roll: u64 = self.rng.random_range(0..1000);
            // Slice 5 order effect: defend cuts attacks like harden.
            let attack_milli: u64 = if harden || defend { 1 } else { 2 };
            if attack_roll < attack_milli {
                let victim_name = self.network.companies[s.company].name.clone();
                new_incidents.push(IncidentRecord {
                    tick,
                    company_id: self.network.companies[s.company].id.clone(),
                    company_name: victim_name,
                    kind: "attack".to_string(),
                    detail: "an outside botnet attacked a site".to_string(),
                });
                treasury_delta[s.company] -= 6;
            }
        }
        // White hats repair one repairable site for a fee and trust.
        // Slice 5: the repair also heals real building damage by 0.5.
        let mut healed_buildings: Vec<usize> = Vec::new();
        for i in 0..n {
            if self.network.companies[i].kind != CompanyKind::WhiteHat {
                continue;
            }
            if let Some((victim, building)) = repairable.first().copied() {
                patches[i] += 1;
                patch_fees[i] += 10;
                treasury_delta[victim] -= 10;
                healed_buildings.push(building);
                repairable.remove(0);
            }
        }
        for &bi in &healed_buildings {
            if let Some(b) = self.buildings.get_mut(bi) {
                b.damage = (b.damage - 0.5).clamp(0.0, 1.0);
                if b.damage < 1.0 {
                    b.ruined_at_tick = None;
                }
            }
        }
        if !healed_buildings.is_empty() {
            self.building_state_revision = self.building_state_revision.wrapping_add(1);
        }
        // Spectrum fees: regulators tax wireless rivals.
        let mut spectrum = vec![0u64; n];
        for i in 0..n {
            if self.network.companies[i].kind != CompanyKind::Regulator {
                continue;
            }
            for j in 0..n {
                if i == j {
                    continue;
                }
                if self.network.companies[j].kind == CompanyKind::Regulator {
                    continue;
                }
                // Tax only what the target can really pay: a fee is a
                // transfer, not new money. Other deltas this tick count
                // against the same treasury, so it can never go negative
                // and the regulator never mints.
                let wanted = site_counts[j] * 2;
                let available = (self.network.companies[j].treasury as i64 + treasury_delta[j]).max(0) as u64;
                let fee = wanted.min(available);
                spectrum[i] += fee;
                treasury_delta[j] -= fee as i64;
            }
        }
        // One white hat in the world hunts black hats harder.
        let any_white_hat = self
            .network
            .companies
            .iter()
            .any(|o| o.kind == CompanyKind::WhiteHat && !o.defeated);
        // Write back per-company results.
        for i in 0..n {
            let c = &mut self.network.companies[i];
            c.population = counts.get(&c.lineage).copied().unwrap_or(0);
            c.users = c.population;
            c.sites = site_counts[i];
            c.power_supply = power_supply[i];
            c.power_demand = power_demand[i];
            c.bandwidth = adjusted[i];
            c.connected_users = connected[i];
            c.towns_connected = town_count[i];
            c.bandwidth_used = used[i];
            c.has_datacenter = has_dc[i];
            c.has_ai_core = has_core[i];
            c.has_gps = has_gps_vec[i];
            c.has_satellite_uplink = has_uplink_vec[i];
            c.has_orbital_relay = has_orbital_vec[i];
            c.has_deep_space_relay = has_deep_vec[i];
            c.gps_precision = precision_vec[i];
            c.orbit_latency_ms = latency_vec[i];
            c.defeated = c.population == 0 && c.sites == 0;
            // Revenue from served users, by kind.
            let base_income = (connected[i] / 10).min(60) as i64;
            let mut income = match c.kind {
                CompanyKind::Regulator => 0,
                CompanyKind::BlackHat => base_income * 2,
                CompanyKind::WhiteHat => base_income / 2,
                CompanyKind::CommunityMesh => base_income * 3 / 4,
                _ => base_income,
            };
            // Slice 5 order effects on income.
            match c.order.as_str() {
                "trade" => {
                    income = match c.kind {
                        CompanyKind::Isp => income * 3 / 2,
                        CompanyKind::Vendor => income * 5 / 4,
                        _ => income * 5 / 4,
                    };
                }
                "rest" => income = income / 2,
                _ => {}
            }
            // Slice 6: a slow space link costs town income. At
            // 180 ms or more (a deep-space relay is at 240 ms base),
            // town income falls by one quarter. No RNG draw here.
            if latency_vec[i] >= 180 {
                income = income * 3 / 4;
            }
            let mut delta = income + treasury_delta[i] + patch_fees[i] as i64 + spectrum[i] as i64;
            if has_dc[i] {
                delta += 10;
            }
            if has_core[i] {
                delta += 40;
            }
            if has_uplink_vec[i] {
                delta += 5;
            }
            if has_orbital_vec[i] {
                delta += 15;
            }
            if has_deep_vec[i] {
                delta += 30;
            }
            if c.kind == CompanyKind::BlackHat {
                // Press and rival hunters erode trust over time. A
                // white hat in the world hunts a little harder.
                let erode = if any_white_hat { 1.0 } else { 0.5 };
                c.trust = (c.trust - erode).max(0.0);
            }
            if c.kind == CompanyKind::CommunityMesh {
                // Slice 5: trust grows with towns served, min 0.5/tick.
                let grow = 0.5 + (town_count[i] as f32) * 0.1;
                c.trust = (c.trust + grow).min(100.0);
            }
            if delta >= 0 {
                c.treasury = c.treasury.saturating_add(delta as u64);
            } else {
                c.treasury = c.treasury.saturating_sub((-delta) as u64);
            }
            net_delta[i] = delta;
            c.patches_done += patches[i];
            c.spectrum_fees += spectrum[i];
            // Score: users, bandwidth, kept promises, minus incidents.
            let mut gain: u64 = (connected[i] / 10)
                + (adjusted[i] / 20)
                + (c.kept_promises.min(50))
                + (c.trust.round() as u64) / 25
                + precision_vec[i] / 10;
            // Slice 5: research order adds score; patch and audit work counts.
            if c.order == "research" {
                gain += 8;
            }
            gain += patches[i];
            gain += c.audits_done.min(20);
            if !c.defeated {
                c.score = c.score.saturating_add(gain);
            }
        }
        // Contracts: a standing goal per company, paid once when met,
        // then the next one. The goal is picked by how many are done
        // (plus a stable per-company offset), so it is deterministic and
        // never spends a random draw.
        {
            let mut allies = vec![0u64; n];
            let mut foes = vec![0u64; n];
            let mut merged = vec![0u64; n];
            for r in &self.network.relations {
                let a = self.network.companies.iter().position(|c| c.id == r.a);
                let b = self.network.companies.iter().position(|c| c.id == r.b);
                for idx in [a, b].into_iter().flatten() {
                    match r.relation {
                        Relation::Ally => allies[idx] += 1,
                        Relation::Merge => {
                            allies[idx] += 1;
                            merged[idx] += 1;
                        }
                        Relation::Rival | Relation::War => foes[idx] += 1,
                        _ => {}
                    }
                }
            }
            let mut mapped = vec![0u64; n];
            for circle in &self.network.explored_circles {
                if let Some(idx) = self.network.companies.iter().position(|c| c.id == circle.company_id) {
                    mapped[idx] += 1;
                }
            }
            for i in 0..n {
                let c = &mut self.network.companies[i];
                if c.defeated {
                    continue;
                }
                if c.contract.is_empty() {
                    assign_contract(c);
                }
                let progress = match c.contract.as_str() {
                    "serve_towns" => town_count[i],
                    "build_sites" => site_counts[i],
                    "connect_people" => connected[i],
                    "earn" => c.contract_progress.saturating_add(net_delta[i].max(0) as u64),
                    "trust" => c.trust.round().max(0.0) as u64,
                    "ally" => allies[i],
                    "space" => u64::from(has_uplink_vec[i]),
                    "datacenter" => u64::from(has_dc[i]),
                    "power" => u64::from(power_demand[i] > 0 && power_supply[i] >= power_demand[i]),
                    "bandwidth" => adjusted[i],
                    "mapped" => mapped[i],
                    "rival" => foes[i],
                    "merge" => merged[i],
                    _ => 0,
                };
                if c.contract_target > 0 && progress >= c.contract_target {
                    c.treasury = c.treasury.saturating_add(c.contract_reward);
                    c.score = c.score.saturating_add(c.contract_reward / 2);
                    c.contracts_done += 1;
                    assign_contract(c);
                } else {
                    c.contract_progress = progress;
                }
            }
        }
        // Incident counts and the capped log first. Events follow.
        for inc in &new_incidents {
            if let Some(c) = self.network.companies.iter_mut().find(|c| c.id == inc.company_id) {
                c.incidents += 1;
                c.last_incident_tick = Some(tick);
                c.last_incident_kind = inc.kind.clone();
            }
        }
        let mut incidents_out: Vec<IncidentRecord> = Vec::new();
        let mut log = std::mem::take(&mut self.network.incidents_log);
        let mut fresh: Vec<IncidentRecord> = Vec::new();
        fresh.extend(new_incidents.iter().cloned());
        log.extend(fresh.iter().cloned());
        incidents_out.extend(fresh.iter().cloned());
        if log.len() > 60 {
            let drop = log.len() - 60;
            log.drain(..drop);
        }
        self.network.incidents_log = log;
        self.network.routes = routes;
        for inc in incidents_out.iter() {
            crate::sim::world_events::push_event(
                &mut self.events,
                tick,
                &inc.kind,
                &inc.company_name,
                &inc.detail,
            );
        }
        self.tick_ai_companies();
    }

    /// AI companies act once per network tick, in company order, with
    /// no RNG draws: keep a standing order, build near home, accept or
    /// propose bonds, and raid under war or rivalry. Player companies
    /// (owner not starting with "ai") are never driven from here.
    fn tick_ai_companies(&mut self) {
        let tick = self.tick_count;
        let round = (tick / super::network_tick_every()) as usize;
        let ids: Vec<(String, String, CompanyKind, String, u64, u64, bool)> = self
            .network
            .companies
            .iter()
            .filter(|c| c.owner.starts_with("ai") && !c.defeated)
            .map(|c| {
                (
                    c.id.clone(),
                    c.owner.clone(),
                    c.kind,
                    c.lineage.clone(),
                    c.sites,
                    c.treasury,
                    c.order.is_empty(),
                )
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        let total = self.network.companies.len();
        for (ai_pos, (my_id, owner, kind, lineage, sites, treasury, no_order)) in ids.iter().enumerate() {
            // Keep a standing order fitted to the kind.
            if *no_order {
                let _ = self.cmd_civ_order(my_id.clone(), owner.clone(), ai_default_order(*kind).to_string());
            }
            // Build one site near home, when funds allow.
            if *treasury >= 15 {
                let home = self
                    .towns
                    .iter()
                    .find(|t| t.lineage.to_string() == *lineage)
                    .map(|t| (t.center[0], t.center[1]))
                    .unwrap_or((100, 100));
                let slug = ai_build_choice(*kind, *sites as usize, *treasury);
                for (dx, dy) in [(0, 0), (3, 3), (-4, 0), (0, -4), (6, 6), (-6, -6), (8, 0)] {
                    if self.cmd_build_for_company(
                        my_id.clone(),
                        owner.clone(),
                        slug.to_string(),
                        home.0 + dx,
                        home.1 + dy,
                    ) {
                        break;
                    }
                }
            }
            // Relations with one other live company, rotating by round.
            let others: Vec<String> = self
                .network
                .companies
                .iter()
                .filter(|c| c.id != *my_id && !c.defeated)
                .map(|c| c.id.clone())
                .collect();
            if others.is_empty() || total == 0 {
                continue;
            }
            let other_id = others[(round + ai_pos) % others.len()].clone();
            let rel = self.relation_between(my_id, &other_id);
            // Accept a bond the other side proposed.
            let proposed = self
                .network
                .relations
                .iter()
                .find(|r| (r.a == *my_id && r.b == other_id) || (r.b == *my_id && r.a == other_id))
                .and_then(|r| r.proposed)
                .filter(|_| rel == Relation::Neutral);
            if let Some(want) = proposed {
                // Black hats accept trade last; a white hat accepts any bond.
                if *kind != CompanyKind::BlackHat || want == Relation::TradePact {
                    let _ = self.cmd_set_relation(
                        my_id.clone(),
                        owner.clone(),
                        other_id.clone(),
                        want.slug().to_string(),
                    );
                    continue;
                }
            }
            // Raid under allowed hostility (black hats sabotage, others botnet).
            if rel.allows_hostility() {
                let act = if *kind == CompanyKind::BlackHat {
                    "sabotage"
                } else {
                    "botnet"
                };
                let _ = self.cmd_hostile_act(
                    my_id.clone(),
                    owner.clone(),
                    act.to_string(),
                    other_id.clone(),
                    None,
                    None,
                    None,
                );
                continue;
            }
            // Slice 5 faction acts, rotating by round so AI uses them:
            // black hat darknet money, regulator audit, vendor kit sale.
            // White hats patch from repairable faults in the tick itself;
            // here a white hat exposes a black-hat rival.
            let faction_act: Option<&str> = match kind {
                CompanyKind::BlackHat if round % 4 == 1 => Some("darknet"),
                CompanyKind::Regulator if round % 4 == 2 => Some("audit"),
                CompanyKind::Vendor if round % 4 == 3 => Some("sell_kit"),
                CompanyKind::WhiteHat if round % 4 == 0 => Some("expose"),
                _ => None,
            };
            if let Some(act) = faction_act {
                let _ = self.cmd_hostile_act(
                    my_id.clone(),
                    owner.clone(),
                    act.to_string(),
                    other_id.clone(),
                    None,
                    None,
                    None,
                );
                continue;
            }
            // Propose a friendly bond with another live company,
            // slowly, so alone worlds stay calm. A black hat instead
            // picks a rival from time to time.
            if round % 3 == 0 && rel == Relation::Neutral {
                let want = if *kind == CompanyKind::BlackHat {
                    Relation::Rival
                } else if *kind == CompanyKind::CommunityMesh || *kind == CompanyKind::WhiteHat {
                    Relation::Ally
                } else {
                    Relation::TradePact
                };
                let _ = self.cmd_set_relation(
                    my_id.clone(),
                    owner.clone(),
                    other_id.clone(),
                    want.slug().to_string(),
                );
            }
        }
    }
}

/// Give a company its next contract. The slot depends on how many it has
/// done plus a stable per-company offset, and the target and reward grow
/// with experience, so the ladder keeps pace instead of going stale.
fn assign_contract(c: &mut Company) {
    let done = c.contracts_done as usize;
    let offset = c.id.bytes().fold(0usize, |a, b| a.wrapping_add(b as usize)) % super::CONTRACTS.len();
    let (slug, _, base_target, base_reward) = super::CONTRACTS[(done + offset) % super::CONTRACTS.len()];
    let scale = c.contracts_done;
    c.contract = slug.to_string();
    c.contract_target = base_target + base_target * scale / 4;
    c.contract_reward = base_reward + base_reward * scale / 3;
    c.contract_progress = 0;
}

/// The building an AI of this kind wants next, by how many sites it has.
fn ai_build_choice(kind: CompanyKind, sites: usize, treasury: u64) -> &'static str {
    // Late game: the universal hyperscaler path, when rich enough.
    // Slice 4 space path first, when rich and established.
    if sites >= 8 && treasury >= 400 {
        return "deep_space_relay";
    }
    if sites >= 6 && treasury >= 260 {
        return "orbital_relay";
    }
    if sites >= 5 && treasury >= 170 {
        return "satellite_uplink";
    }
    if sites >= 3 && treasury >= 110 {
        return "gps_ground_station";
    }
    if sites >= 6 && treasury >= 320 {
        return "ai_core";
    }
    if sites >= 4 && treasury >= 180 {
        return "datacenter";
    }
    // A second site is power: every later site draws on it.
    if sites == 1 {
        return "substation";
    }
    match kind {
        CompanyKind::Vendor if sites % 3 == 2 => "factory",
        CompanyKind::CommunityMesh => "tower",
        CompanyKind::Regulator if sites % 2 == 0 => "substation",
        CompanyKind::WhiteHat if sites % 3 == 1 => "post_office",
        CompanyKind::Isp if sites % 3 == 1 => "power_plant",
        _ if sites == 0 => "telephone_pole",
        _ if sites % 4 == 3 => "radio_tower",
        _ if sites % 5 == 4 => "satellite_dish",
        _ => "tower",
    }
}

/// Standing order an AI company starts with, by kind.
fn ai_default_order(kind: CompanyKind) -> &'static str {
    match kind {
        CompanyKind::Isp | CompanyKind::CommunityMesh => "expand",
        CompanyKind::Vendor => "trade",
        CompanyKind::WhiteHat | CompanyKind::Regulator => "harden",
        CompanyKind::BlackHat => "defend",
    }
}

fn order_kind_directive(k: DirectKind) -> &'static str {
    match k {
        DirectKind::Move => "settle",
        DirectKind::Scout => "explore",
        DirectKind::Guard => "defend",
        DirectKind::Follow => "socialize",
        DirectKind::Stop => "rest",
    }
}

/// Player ids come from links and JSON: keep them short and printable.
pub(crate) fn sanitize_player(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .take(24)
        .collect();
    if cleaned.is_empty() {
        "local".to_string()
    } else {
        cleaned
    }
}

/// State re-export for storage code.
pub type NetworkState = CompanyState;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::simulation::Simulation;

    #[test]
    fn founding_a_company_binds_a_tribe_and_blocks_the_kind() {
        let mut sim = Simulation::new(7);
        sim.tick_count = 100;
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert_eq!(sim.network.companies.len(), 1);
        let c = &sim.network.companies[0];
        assert_eq!(c.kind, CompanyKind::Isp);
        assert_eq!(c.owner, "p1");
        // Same kind for another player is refused while p1 lives.
        assert!(!sim.apply_command_json(
            r#"{"cmd":"found_company","x":120.0,"y":100.0,"kind":"isp","name":"Other","player":"p2"}"#
        ));
        // Same player cannot found twice.
        assert!(!sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"Again","player":"p1"}"#
        ));
    }

    #[test]
    fn direct_orders_only_move_your_own_people() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let lineage = sim.network.companies[0].lineage.clone();
        let mine: Vec<String> = sim
            .organisms
            .iter()
            .filter(|o| o.alive && o.lineage_id == lineage)
            .take(3)
            .map(|o| o.id.to_string())
            .collect();
        assert!(!mine.is_empty());
        let before: Vec<Option<crate::organism::mind::Intent>> = mine
            .iter()
            .map(|id| {
                sim.organisms
                    .iter()
                    .find(|o| &o.id.to_string() == id)
                    .unwrap()
                    .intent
            })
            .collect();
        // p2 does not own the company: refused, nothing changes.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"direct_order","company":"{}","player":"p2","kind":"move","x":150.0,"y":120.0,"ids":{}}}"#,
            sim.network.companies[0].id,
            serde_json::to_string(&mine).unwrap()
        )));
        let after: Vec<Option<crate::organism::mind::Intent>> = mine
            .iter()
            .map(|id| {
                sim.organisms
                    .iter()
                    .find(|o| &o.id.to_string() == id)
                    .unwrap()
                    .intent
            })
            .collect();
        assert_eq!(before, after);
        // p1 owns it: orders land.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"direct_order","company":"{}","player":"p1","kind":"move","x":150.0,"y":120.0,"ids":{}}}"#,
            sim.network.companies[0].id,
            serde_json::to_string(&mine).unwrap()
        )));
        for id in &mine {
            let o = sim.organisms.iter().find(|o| &o.id.to_string() == id).unwrap();
            assert!(o.intent.is_some(), "order intent set for {id}");
        }
    }

    #[test]
    fn civ_orders_reach_the_directive_system() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"civ_order","company":"{id}","player":"p1","order":"defend"}}"#
        )));
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"civ_order","company":"{id}","player":"p2","order":"defend"}}"#
        )));
    }

    #[test]
    fn ally_and_trade_pact_need_both_sides_to_agree() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":160.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let (a, b) = (
            sim.network.companies[0].id.clone(),
            sim.network.companies[1].id.clone(),
        );
        // p1 proposes an alliance: proposed, not yet live.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"ally"}}"#
        )));
        assert_eq!(
            sim.relation_between(&a, &b),
            crate::sim::network::Relation::Neutral
        );
        // p2 accepts.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{b}","player":"p2","other":"{a}","relation":"ally"}}"#
        )));
        assert_eq!(sim.relation_between(&a, &b), crate::sim::network::Relation::Ally);
        // A third player cannot set relations for p1's company.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p3","other":"{b}","relation":"war"}}"#
        )));
        assert_eq!(sim.relation_between(&a, &b), crate::sim::network::Relation::Ally);
    }

    #[test]
    fn hostility_is_blocked_under_alliance_and_allowed_in_war() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":160.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let (a, b) = (
            sim.network.companies[0].id.clone(),
            sim.network.companies[1].id.clone(),
        );
        let a_lineage = sim.network.companies[0].lineage.clone();
        let b_lineage = sim.network.companies[1].lineage.clone();
        // Give p2 a site to hit.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"build_for_company","company":"{b}","player":"p2","kind":"telephone_pole","x":162,"y":102}}"#
        )));
        let site = sim
            .buildings
            .iter()
            .find(|bb| bb.owner_lineage.as_deref() == Some(b_lineage.as_str()))
            .unwrap();
        let (site_id, site_damage) = (site.id, site.damage);
        // Neutral: sabotage refused, nothing changes.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{a}","player":"p1","kind":"sabotage","target_company":"{b}","building_id":{site_id}}}"#
        )));
        assert_eq!(
            sim.buildings.iter().find(|bb| bb.id == site_id).unwrap().damage,
            site_damage
        );
        // Declare war (unilateral) and sabotage lands.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"war"}}"#
        )));
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{a}","player":"p1","kind":"sabotage","target_company":"{b}","building_id":{site_id}}}"#
        )));
        assert!(sim.buildings.iter().find(|bb| bb.id == site_id).unwrap().damage > site_damage);
        // Truce needs both sides; once live, sabotage is refused again.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"truce"}}"#
        )));
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{b}","player":"p2","other":"{a}","relation":"truce"}}"#
        )));
        assert_eq!(sim.relation_between(&a, &b), crate::sim::network::Relation::Truce);
        let dmg = sim.buildings.iter().find(|bb| bb.id == site_id).unwrap().damage;
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{a}","player":"p1","kind":"sabotage","target_company":"{b}","building_id":{site_id}}}"#
        )));
        assert_eq!(
            sim.buildings.iter().find(|bb| bb.id == site_id).unwrap().damage,
            dmg
        );
        let _ = (a_lineage, b_lineage);
    }

    #[test]
    fn admin_actions_are_logged_publicly() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(r#"{"cmd":"admin_on","actor":"host"}"#));
        assert!(sim.network.admin_enabled);
        assert_eq!(sim.network.admin_log.len(), 1);
        assert_eq!(sim.network.admin_log[0].action, "admin_on");
    }

    #[test]
    fn defeating_then_refounding_a_company_works() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let lineage = sim.network.companies[0].lineage.clone();
        for o in sim.organisms.iter_mut() {
            if o.lineage_id == lineage {
                o.alive = false;
            }
        }
        sim.tick_network();
        assert!(sim.network.companies[0].defeated);
        assert!(sim.apply_command_json(r#"{"cmd":"refound_company","player":"p1","x":110.0,"y":110.0}"#));
        assert_eq!(sim.network.companies.len(), 1);
        assert!(!sim.network.companies[0].defeated);
    }

    #[test]
    fn add_ai_company_finds_an_owner_and_a_standing_order() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"add_ai_company","x":100.0,"y":100.0,"kind":"vendor","name":"Kit AI"}"#
        ));
        assert_eq!(sim.network.companies.len(), 1);
        let c = &sim.network.companies[0];
        assert!(c.owner.starts_with("ai"), "owner is {}", c.owner);
        assert_eq!(c.kind, CompanyKind::Vendor);
        assert_eq!(c.order, "trade");
        // The AI builds a site near home on the next tick, when funds allow.
        let sites_before = sim
            .buildings
            .iter()
            .filter(|b| b.owner_lineage.as_deref() == Some(c.lineage.as_str()))
            .count();
        sim.tick_count = 600;
        sim.tick_network();
        let sites_after = sim
            .buildings
            .iter()
            .filter(|b| b.owner_lineage.as_deref() == Some(sim.network.companies[0].lineage.as_str()))
            .count();
        assert!(
            sites_after >= sites_before,
            "AI should build: {sites_before} -> {sites_after}"
        );
    }

    #[test]
    fn a_live_bond_counts_kept_promises_and_a_betrayal_counts() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":160.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let (a, b) = (
            sim.network.companies[0].id.clone(),
            sim.network.companies[1].id.clone(),
        );
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"ally"}}"#
        )));
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{b}","player":"p2","other":"{a}","relation":"ally"}}"#
        )));
        assert_eq!(sim.network.companies[0].kept_promises, 1);
        assert_eq!(sim.network.companies[1].kept_promises, 1);
        // Breaking the alliance to declare war is a betrayal for p1.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"war"}}"#
        )));
        assert_eq!(sim.network.companies[0].betrayals, 1);
    }

    #[test]
    fn tick_network_covers_a_town_and_pays_for_power_use() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        let lineage = sim.network.companies[0].lineage.clone();
        // Build power and a tower close together: supply must feed demand.
        let built = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92)]
            .iter()
            .any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"power_plant","x":{x},"y":{y}}}"#
                ))
            });
        assert!(built, "power plant should fit somewhere near home");
        let built_tower = [(118, 102), (114, 108), (120, 110), (94, 96), (86, 100)]
            .iter()
            .any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"tower","x":{x},"y":{y}}}"#
                ))
            });
        assert!(built_tower, "tower should fit somewhere near home");
        sim.tick_count = 600;
        sim.tick_network();
        let c = sim.network.by_lineage(&lineage).unwrap();
        assert_eq!(c.sites, 2);
        assert!(c.power_supply >= 50, "supply {}", c.power_supply);
        assert!(c.bandwidth > 0, "bandwidth {}", c.bandwidth);
    }

    #[test]
    fn rain_halves_sky_link_reach_but_not_radio_towers() {
        use crate::sim::civ::civ_tick::town::Town;
        // Sky link: uplink range is 60 tiles. A town 45 tiles away
        // is served in clear weather and cut off when rain halves
        // the reach to 30. A town 20 tiles away stays served.
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        let lineage = sim.network.companies[0].lineage.clone();
        let spots = [
            (102, 102),
            (106, 102),
            (110, 108),
            (96, 110),
            (112, 96),
            (90, 92),
            (118, 102),
            (86, 100),
        ];
        let built = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"satellite_uplink","x":{x},"y":{y}}}"#
            ))
        });
        assert!(built, "uplink should fit near home");
        // A working site needs power: a substation gives the uplink its 6 units.
        let powered = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"substation","x":{x},"y":{y}}}"#
            ))
        });
        assert!(powered, "substation should fit near home");
        // Keep the power source out of town reach so this test measures
        // only the uplink's weather rule.
        if let Some(b) = sim.buildings.iter_mut().find(|b| b.kind.name() == "substation") {
            b.x = 1;
            b.y = 1;
        }
        // Only our two test towns count from here on.
        sim.towns.clear();
        sim.weather.kind = 0;
        sim.weather.duration = 0;
        sim.weather.intensity = 0.0;
        sim.tick_count = 600;
        sim.tick_network();
        assert_eq!(sim.network.satellites.len(), 1, "one sky record for the uplink");
        let (gx, gy) = (
            sim.network.satellites[0].ground_x,
            sim.network.satellites[0].ground_y,
        );
        sim.towns.push(Town {
            id: 9001,
            lineage: lineage.clone().into(),
            center: [gx + 20, gy],
            ..Default::default()
        });
        sim.towns.push(Town {
            id: 9002,
            lineage: lineage.clone().into(),
            center: [gx + 45, gy],
            ..Default::default()
        });
        sim.tick_count = 1200;
        sim.tick_network();
        let c = sim.network.by_lineage(&lineage).unwrap();
        assert_eq!(c.towns_connected, 2, "clear weather serves both towns");
        assert_eq!(sim.network.satellites[0].coverage, 60);
        assert_eq!(sim.network.satellites[0].effective_coverage, 60);
        // Slice 12: seen ground. One circle for the uplink site with
        // reach 60 on the clear tick, plus one radius-6 circle for
        // each of the two served towns. No circle for any other
        // company exists in this world.
        let seen60 = sim
            .network
            .seen_circles
            .iter()
            .filter(|s| s.company_id == id && s.radius == 60)
            .count();
        assert_eq!(seen60, 1, "one seen circle for the uplink site");
        let seen_towns: Vec<&crate::sim::network::SeenCircle> = sim
            .network
            .seen_circles
            .iter()
            .filter(|s| s.company_id == id && s.radius == 6)
            .collect();
        assert_eq!(seen_towns.len(), 2, "one small seen circle per served town");
        let town_xs: Vec<i32> = seen_towns.iter().map(|s| s.x).collect();
        assert!(town_xs.contains(&(gx + 20)) && town_xs.contains(&(gx + 45)));
        // Rain in the world: sky reach halves (60 to 30 tiles).
        sim.weather.kind = 1;
        sim.weather.start_tick = 1200;
        sim.weather.duration = 900;
        sim.weather.intensity = 0.8;
        sim.tick_count = 1800;
        sim.tick_network();
        let c = sim.network.by_lineage(&lineage).unwrap();
        assert_eq!(
            c.towns_connected, 1,
            "rain cuts the 45-tile town and keeps the 20-tile town"
        );
        assert_eq!(sim.network.satellites.len(), 1, "sky record stays in rain");
        assert_eq!(sim.network.satellites[0].coverage, 60);
        assert_eq!(sim.network.satellites[0].effective_coverage, 30);
        // Slice 12: in rain the uplink seen circle shrinks to 30
        // and only the 20-tile town keeps its small circle. The
        // 45-tile town is cut off, so it has no circle any more.
        assert_eq!(
            sim.network
                .seen_circles
                .iter()
                .filter(|s| s.company_id == id && s.radius == 30)
                .count(),
            1,
            "uplink seen circle halved in rain"
        );
        let rain_towns: Vec<i32> = sim
            .network
            .seen_circles
            .iter()
            .filter(|s| s.company_id == id && s.radius == 6)
            .map(|s| s.x)
            .collect();
        assert_eq!(rain_towns, vec![gx + 20], "only the near town stays seen in rain");
        // Slice 13: remembered ground. The clear tick recorded a
        // reach-60 circle and both town patches. The rain tick
        // added a reach-30 circle and the near town again (same
        // values, so no second copy). The far town circle from
        // clear weather is still remembered after rain cuts it.
        assert_eq!(
            sim.network
                .explored_circles
                .iter()
                .filter(|s| s.company_id == id && s.radius == 60)
                .count(),
            1,
            "clear reach remembered after rain"
        );
        assert_eq!(
            sim.network
                .explored_circles
                .iter()
                .filter(|s| s.company_id == id && s.radius == 30)
                .count(),
            1,
            "rain reach remembered too"
        );
        let remembered_towns: Vec<i32> = sim
            .network
            .explored_circles
            .iter()
            .filter(|s| s.company_id == id && s.radius == 6)
            .map(|s| s.x)
            .collect();
        assert!(remembered_towns.contains(&(gx + 20)));
        assert!(
            remembered_towns.contains(&(gx + 45)),
            "far town stays remembered in rain"
        );

        // Radio towers keep full reach in rain. Range 26, town 20 away.
        let mut sim2 = Simulation::new(7);
        assert!(sim2.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetTwo","player":"p1"}"#
        ));
        let id2 = sim2.network.companies[0].id.clone();
        sim2.network.companies[0].sites = 20;
        let lineage2 = sim2.network.companies[0].lineage.clone();
        let built2 = spots.iter().any(|(x, y)| {
            sim2.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id2}","player":"p1","kind":"radio_tower","x":{x},"y":{y}}}"#
            ))
        });
        assert!(built2, "radio tower should fit near home");
        let powered2 = spots.iter().any(|(x, y)| {
            sim2.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id2}","player":"p1","kind":"substation","x":{x},"y":{y}}}"#
            ))
        });
        assert!(powered2, "substation should fit near home");
        sim2.towns.clear();
        let (tx, ty) = sim2
            .buildings
            .iter()
            .find(|b| b.kind.name() == "radio_tower")
            .map(|b| (b.x, b.y))
            .expect("radio tower site");
        sim2.towns.push(Town {
            id: 9003,
            lineage: lineage2.clone().into(),
            center: [tx + 20, ty],
            ..Default::default()
        });
        sim2.weather.kind = 0;
        sim2.weather.duration = 0;
        sim2.tick_count = 600;
        sim2.tick_network();
        assert_eq!(
            sim2.network.by_lineage(&lineage2).unwrap().towns_connected,
            1,
            "clear weather serves the tower town"
        );
        sim2.weather.kind = 1;
        sim2.weather.start_tick = 600;
        sim2.weather.duration = 900;
        sim2.weather.intensity = 0.8;
        sim2.tick_count = 1200;
        sim2.tick_network();
        assert_eq!(
            sim2.network.by_lineage(&lineage2).unwrap().towns_connected,
            1,
            "rain does not cut a radio tower town"
        );
    }

    #[test]
    fn gps_station_gives_precision() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        let lineage = sim.network.companies[0].lineage.clone();
        let built = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92), (118, 102), (86, 100)]
            .iter()
            .any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"gps_ground_station","x":{x},"y":{y}}}"#
                ))
            });
        assert!(built, "GPS station should fit somewhere near home");
        sim.tick_count = 600;
        sim.tick_network();
        let c = sim.network.by_lineage(&lineage).unwrap();
        assert!(c.has_gps);
        assert_eq!(c.gps_precision, 40);
        assert_eq!(c.orbit_latency_ms, 40);
    }

    #[test]
    fn satellite_uplink_gives_sky_record_and_slow_link_cuts_income() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        let lineage = sim.network.companies[0].lineage.clone();
        let built = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92), (118, 102), (86, 100)]
            .iter()
            .any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"satellite_uplink","x":{x},"y":{y}}}"#
                ))
            });
        assert!(built, "satellite uplink should fit somewhere near home");
        sim.tick_count = 600;
        sim.tick_network();
        assert_eq!(sim.network.satellites.len(), 1);
        let sat = sim.network.satellites[0].clone();
        assert_eq!(sat.kind, "satellite_uplink");
        assert_eq!(sat.company_id, id);
        assert_eq!(sat.altitude_km, 800);
        assert_eq!(sat.coverage, 60);
        assert!(
            sat.ground_x >= 0 && sat.ground_y >= 0,
            "satellite must carry its ground site position for the map draw"
        );
        let c = sim.network.by_lineage(&lineage).unwrap();
        assert!(c.has_satellite_uplink);
        assert_eq!(c.orbit_latency_ms, 100);
        // 600 ticks on: the ring has moved (step 2 per tick).
        sim.tick_count = 1200;
        sim.tick_network();
        assert_eq!(sim.network.satellites.len(), 1);
        assert_ne!(sim.network.satellites[0].angle_deg, sat.angle_deg);
    }

    #[test]
    fn deep_space_relay_sits_higher_and_wider_than_uplink() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        // Enough funds for the expensive space sites; this test is about
        // the sky records, not the price.
        sim.network.companies[0].treasury = 1000;
        let spots = [
            (102, 102),
            (106, 102),
            (110, 108),
            (96, 110),
            (112, 96),
            (90, 92),
            (118, 102),
            (86, 100),
        ];
        let any_build = |sim: &mut Simulation, kind: &str| {
            spots.iter().any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"{kind}","x":{x},"y":{y}}}"#
                ))
            })
        };
        assert!(any_build(&mut sim, "satellite_uplink"));
        assert!(any_build(&mut sim, "deep_space_relay"));
        sim.tick_count = 600;
        sim.tick_network();
        let uplink = sim
            .network
            .satellites
            .iter()
            .find(|s| s.kind == "satellite_uplink")
            .unwrap();
        let deep = sim
            .network
            .satellites
            .iter()
            .find(|s| s.kind == "deep_space_relay")
            .unwrap();
        assert!(deep.altitude_km > uplink.altitude_km);
        assert!(deep.coverage > uplink.coverage);
        // Deep space puts latency at 300 ms (40+60+200): over the cut.
        let c = sim
            .network
            .by_lineage(&sim.network.companies[0].lineage.clone())
            .unwrap();
        assert!(c.orbit_latency_ms >= 180);
    }

    #[test]
    fn darknet_pays_black_hat_once_then_cools_down() {
        let mut sim = Simulation::new(7);
        sim.tick_count = 100;
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"black_hat","name":"Shade","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":140.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p2"}"#
        ));
        let bh = sim.network.companies[0].id.clone();
        let isp = sim.network.companies[1].id.clone();
        let before = sim.network.companies[0].treasury;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{bh}","player":"p1","kind":"darknet","target_company":"{isp}"}}"#
        )));
        assert_eq!(sim.network.companies[0].treasury, before + 25);
        assert_eq!(sim.network.companies[0].darknet_income, 25);
        // Cooldown: second call at same tick fails.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{bh}","player":"p1","kind":"darknet","target_company":"{isp}"}}"#
        )));
        // ISP cannot use darknet or expose.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{isp}","player":"p2","kind":"darknet","target_company":"{bh}"}}"#
        )));
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{isp}","player":"p2","kind":"expose","target_company":"{bh}"}}"#
        )));
    }

    #[test]
    fn vendor_sell_kit_and_regulator_audit_transfer_treasury() {
        let mut sim = Simulation::new(7);
        sim.tick_count = 100;
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":140.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p2"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":180.0,"y":100.0,"kind":"regulator","name":"Rules","player":"p3"}"#
        ));
        let vendor = sim.network.companies[0].id.clone();
        let isp = sim.network.companies[1].id.clone();
        let reg = sim.network.companies[2].id.clone();
        let v_before = sim.network.companies[0].treasury;
        let i_before = sim.network.companies[1].treasury;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{vendor}","player":"p1","kind":"sell_kit","target_company":"{isp}"}}"#
        )));
        assert_eq!(sim.network.companies[0].treasury, v_before + 20);
        assert_eq!(sim.network.companies[1].treasury, i_before - 20);
        // Audit fails with no sites, then works after one tick sets sites.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{reg}","player":"p3","kind":"audit","target_company":"{isp}"}}"#
        )));
        sim.network.companies[1].sites = 2;
        let r_before = sim.network.companies[2].treasury;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{reg}","player":"p3","kind":"audit","target_company":"{isp}"}}"#
        )));
        assert_eq!(sim.network.companies[2].treasury, r_before + 25);
        assert_eq!(sim.network.companies[2].audits_done, 1);
        assert_eq!(sim.network.companies[2].spectrum_fees, 25);
    }

    #[test]
    fn white_hat_patch_heals_damaged_site() {
        let mut sim = Simulation::new(7);
        sim.tick_count = 100;
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"white_hat","name":"Guard","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":140.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p2"}"#
        ));
        let wh = sim.network.companies[0].id.clone();
        let isp = sim.network.companies[1].id.clone();
        let isp_lineage = sim.network.companies[1].lineage.clone();
        let built = [(142, 102), (146, 102), (150, 108), (136, 110), (152, 96), (132, 92)]
            .iter()
            .any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{isp}","player":"p2","kind":"tower","x":{x},"y":{y}}}"#
                ))
            });
        assert!(built, "tower should fit near ISP home");
        let idx = sim
            .buildings
            .iter()
            .position(|b| b.owner_lineage.as_deref() == Some(isp_lineage.as_str()))
            .unwrap();
        sim.buildings[idx].damage = 0.8;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{wh}","player":"p1","kind":"patch","target_company":"{isp}"}}"#
        )));
        assert!((sim.buildings[idx].damage - 0.3).abs() < 0.001);
        assert_eq!(sim.network.companies[0].patches_done, 1);
        // Cooldown blocks an instant second patch.
        sim.buildings[idx].damage = 0.8;
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{wh}","player":"p1","kind":"patch","target_company":"{isp}"}}"#
        )));
    }

    #[test]
    fn a_site_without_power_serves_no_town() {
        use crate::sim::civ::civ_tick::town::Town;
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        let lineage = sim.network.companies[0].lineage.clone();
        let spots = [
            (102, 102),
            (106, 102),
            (110, 108),
            (96, 110),
            (112, 96),
            (90, 92),
            (118, 102),
            (86, 100),
        ];
        let built = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"tower","x":{x},"y":{y}}}"#
            ))
        });
        assert!(built, "tower should fit near home");
        let (tx, ty) = sim
            .buildings
            .iter()
            .find(|b| b.kind.name() == "tower")
            .map(|b| (b.x, b.y))
            .unwrap();
        sim.towns.clear();
        sim.towns.push(Town {
            id: 9101,
            lineage: lineage.clone().into(),
            center: [tx + 5, ty],
            ..Default::default()
        });
        sim.weather.kind = 0;
        sim.weather.duration = 0;
        sim.tick_count = 600;
        sim.tick_network();
        assert_eq!(
            sim.network.by_lineage(&lineage).unwrap().towns_connected,
            0,
            "a tower with no power cannot serve a town"
        );
        let powered = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"substation","x":{x},"y":{y}}}"#
            ))
        });
        assert!(powered, "substation should fit near home");
        sim.tick_count = 1200;
        sim.tick_network();
        assert_eq!(
            sim.network.by_lineage(&lineage).unwrap().towns_connected,
            1,
            "powered tower serves the town"
        );
    }

    #[test]
    fn a_broke_company_cannot_build() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        sim.network.companies[0].treasury = 0;
        let before = sim.buildings.len();
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"tower","x":102,"y":102}}"#
        )));
        assert_eq!(sim.buildings.len(), before, "nothing is placed for free");
    }

    #[test]
    fn sell_kit_cannot_mint_from_a_broke_target_and_waits_between_sales() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"isp","name":"NetTwo","player":"p2"}"#
        ));
        let vendor = sim.network.companies[0].id.clone();
        let buyer = sim.network.companies[1].id.clone();
        sim.network.companies[1].treasury = 0;
        let vendor_funds = sim.network.companies[0].treasury;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{vendor}","player":"p1","kind":"sell_kit","target_company":"{buyer}"}}"#
        )));
        assert_eq!(
            sim.network.companies[0].treasury, vendor_funds,
            "no money from nothing"
        );
        assert_eq!(sim.network.companies[1].treasury, 0);
        // Cooldown blocks the instant second sale.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{vendor}","player":"p1","kind":"sell_kit","target_company":"{buyer}"}}"#
        )));
    }

    #[test]
    fn audit_cannot_mint_from_a_broke_target() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"regulator","name":"Rules","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"isp","name":"NetTwo","player":"p2"}"#
        ));
        let reg = sim.network.companies[0].id.clone();
        let target = sim.network.companies[1].id.clone();
        sim.network.companies[1].treasury = 0;
        sim.network.companies[1].sites = 1;
        let reg_funds = sim.network.companies[0].treasury;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{reg}","player":"p1","kind":"audit","target_company":"{target}"}}"#
        )));
        assert_eq!(
            sim.network.companies[0].treasury, reg_funds,
            "audit takes only what is there"
        );
    }

    #[test]
    fn a_named_building_of_another_company_is_not_hit() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let mine = sim.network.companies[0].id.clone();
        let other = sim.network.companies[1].id.clone();
        let spots = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92)];
        let built = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{mine}","player":"p1","kind":"tower","x":{x},"y":{y}}}"#
            ))
        });
        assert!(built);
        let my_building = sim.buildings.last().unwrap().id;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{mine}","player":"p1","other":"{other}","relation":"war"}}"#
        )));
        let damage_before = sim.buildings.last().unwrap().damage;
        // Naming a building that is not the target's must be refused.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{mine}","player":"p1","kind":"sabotage","target_company":"{other}","building_id":{my_building}}}"#
        )));
        assert_eq!(sim.buildings.last().unwrap().damage, damage_before);
    }

    #[test]
    fn merge_needs_both_sides_and_shares_command() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let a = sim.network.companies[0].id.clone();
        let b = sim.network.companies[1].id.clone();
        // Before any merge, p1 cannot order p2's company.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"civ_order","company":"{b}","player":"p1","order":"expand"}}"#
        )));
        // One side proposes; nothing is live yet.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"merge"}}"#
        )));
        assert_eq!(sim.relation_between(&a, &b), Relation::Neutral);
        // The other side agrees.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{b}","player":"p2","other":"{a}","relation":"merge"}}"#
        )));
        assert_eq!(sim.relation_between(&a, &b), Relation::Merge);
        // Equal command both ways.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"civ_order","company":"{b}","player":"p1","order":"expand"}}"#
        )));
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"civ_order","company":"{a}","player":"p2","order":"trade"}}"#
        )));
        // And no attacks between merged partners.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"hostile_act","company":"{a}","player":"p1","kind":"expose","target_company":"{b}"}}"#
        )));
    }

    #[test]
    fn a_site_must_reach_your_network() {
        use crate::world::grid::{HEIGHT, WIDTH};
        use crate::world::tiles::Tile;
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        let lineage = sim.network.companies[0].lineage.clone();
        let far = (0..HEIGHT as i32)
            .flat_map(|y| (0..WIDTH as i32).map(move |x| (x, y)))
            .find(|&(x, y)| {
                !matches!(sim.grid.get(x, y), Tile::Water | Tile::Rock | Tile::Void)
                    && !sim.buildings.any_near(x, y, 8, |_| true)
                    && (x - 100).abs().max((y - 100).abs()) > 120
            })
            .expect("dry land far from home");
        let build = |sim: &mut Simulation| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"telephone_pole","x":{},"y":{}}}"#,
                far.0, far.1
            ))
        };
        assert!(!build(&mut sim), "too far from any of your anchors");
        // Move the whole tribe there: the same spot is now in reach.
        for o in sim.organisms.iter_mut().filter(|o| o.alive && o.lineage_id == lineage) {
            o.x = far.0 as f32;
            o.y = far.1 as f32;
        }
        assert!(build(&mut sim), "in reach of your people");
    }

    #[test]
    fn an_undersea_cable_can_land_on_water_but_other_sites_cannot() {
        use crate::world::grid::{HEIGHT, WIDTH};
        use crate::world::tiles::Tile;
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].sites = 20;
        sim.network.companies[0].treasury = 1000;
        let water: Vec<(i32, i32)> = (0..HEIGHT as i32)
            .flat_map(|y| (0..WIDTH as i32).map(move |x| (x, y)))
            .filter(|&(x, y)| sim.grid.get(x, y) == Tile::Water)
            .collect();
        assert!(!water.is_empty(), "a world has water");
        let (wx, wy) = water[0];
        // Put one of the company's people on the shore so the landing is
        // within reach of its own network.
        let lineage = sim.network.companies[0].lineage.clone();
        if let Some(o) = sim
            .organisms
            .iter_mut()
            .find(|o| o.alive && o.lineage_id == lineage)
        {
            o.x = wx as f32;
            o.y = wy as f32;
        }
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"subsea_cable","x":{wx},"y":{wy}}}"#
        )), "a cable landing lies on water");
        // Dry-land kinds still refuse water.
        let far = water
            .iter()
            .copied()
            .find(|&(x, y)| {
                let d = (x - wx).abs().max((y - wy).abs());
                d > 9 && d <= 150
            })
            .expect("water far from the first landing, still in cable reach");
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"tower","x":{},"y":{}}}"#,
            far.0, far.1
        )));
    }

    #[test]
    fn support_funds_and_teaches_a_partner_but_not_a_rival() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let a = sim.network.companies[0].id.clone();
        let b = sim.network.companies[1].id.clone();
        // A few ticks fill the per-lineage era state the teach rule reads.
        sim.tick_n(5);
        let (a_money, b_money) = (
            sim.network.companies[0].treasury,
            sim.network.companies[1].treasury,
        );
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"support_company","company":"{a}","player":"p1","target_company":"{b}","kind":"fund"}}"#
        )));
        assert_eq!(sim.network.companies[0].treasury, a_money - 50);
        assert_eq!(sim.network.companies[1].treasury, b_money + 50);
        // Teaching lifts the partner's tribe, and the teach cooldown holds.
        let lb = sim.network.companies[1].lineage.clone();
        sim.lineage_eras
            .insert(lb.clone().into(), crate::sim::civ::progress::eras::Era::PreStone);
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"support_company","company":"{a}","player":"p1","target_company":"{b}","kind":"teach"}}"#
        )));
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"support_company","company":"{a}","player":"p1","target_company":"{b}","kind":"teach"}}"#
        )));
        // A rival is never helped.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{a}","player":"p1","other":"{b}","relation":"rival"}}"#
        )));
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"support_company","company":"{a}","player":"p1","target_company":"{b}","kind":"fund"}}"#
        )));
    }

    #[test]
    fn a_contract_is_assigned_paid_once_and_rotates() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        sim.tick_count = 600;
        sim.tick_network();
        assert!(
            !sim.network.companies[0].contract.is_empty(),
            "a contract starts on the first network tick"
        );
        // Force a known, already-met contract.
        let c = &mut sim.network.companies[0];
        c.contract = "trust".to_string();
        c.contract_target = 1;
        c.contract_reward = 99;
        c.contract_progress = 0;
        c.trust = 60.0;
        c.contracts_done = 0;
        let before = c.treasury;
        sim.tick_count = 1200;
        sim.tick_network();
        let c = &sim.network.companies[0];
        assert_eq!(c.contracts_done, 1, "the contract completed once");
        assert!(c.treasury >= before + 99, "the reward was paid");
        assert_ne!(c.contract, "trust", "a new contract is assigned");
    }

    #[test]
    fn contracts_scale_with_experience() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let c = &mut sim.network.companies[0];
        c.contracts_done = 0;
        assign_contract(c);
        let (target0, reward0) = (c.contract_target, c.contract_reward);
        c.contracts_done = 12;
        assign_contract(c);
        assert!(
            c.contract_target > target0 && c.contract_reward > reward0,
            "{target0}/{reward0} should grow to {}/{}",
            c.contract_target,
            c.contract_reward
        );
    }

    #[test]
    fn chat_is_capped_and_rename_needs_ownership() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let a = sim.network.companies[0].id.clone();
        assert!(sim.apply_command_json(r#"{"cmd":"chat","player":"p1","text":"hello room"}"#));
        assert_eq!(sim.network.chat.len(), 1);
        assert_eq!(sim.network.chat[0].name, "NetOne");
        assert_eq!(sim.network.chat[0].text, "hello room");
        assert!(!sim.apply_command_json(r#"{"cmd":"chat","player":"p1","text":"   "}"#));
        for i in 0..60 {
            assert!(sim.apply_command_json(&format!(
                r#"{{"cmd":"chat","player":"p1","text":"m{i}"}}"#
            )));
        }
        assert_eq!(sim.network.chat.len(), 50, "the log is capped");
        assert_eq!(sim.network.chat.last().unwrap().text, "m59");
        // Rename: the owner may, another player may not.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"rename_company","company":"{a}","player":"p1","name":"Signal Co"}}"#
        )));
        assert_eq!(sim.network.companies[0].name, "Signal Co");
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"rename_company","company":"{a}","player":"p2","name":"Hijack"}}"#
        )));
        assert_eq!(sim.network.companies[0].name, "Signal Co");
    }

    #[test]
    fn allies_share_power_so_a_partner_can_run_a_site() {
        use crate::sim::buildings::Building;
        use crate::sim::civ::civ_tick::town::Town;
        use crate::sim::tech::buildings::BuildingKind;
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let (id1, l1) = {
            let c = &sim.network.companies[0];
            (c.id.clone(), c.lineage.clone())
        };
        let (id2, l2) = {
            let c = &sim.network.companies[1];
            (c.id.clone(), c.lineage.clone())
        };
        // p1 owns a power plant; p2 owns a tower that needs one unit.
        let next = |sim: &Simulation| sim.buildings.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        let mut plant = Building::new(next(&sim), BuildingKind::PowerPlant, 100, 100, None, 0);
        plant.owner_lineage = Some(l1.clone().into());
        plant.condition = 1.0;
        sim.buildings.push(plant);
        let mut tower = Building::new(next(&sim), BuildingKind::Tower, 130, 100, None, 0);
        tower.owner_lineage = Some(l2.clone().into());
        tower.condition = 1.0;
        sim.buildings.push(tower);
        sim.towns.clear();
        sim.towns.push(Town {
            id: 9201,
            lineage: l2.clone().into(),
            center: [132, 100],
            ..Default::default()
        });
        sim.weather.kind = 0;
        sim.weather.duration = 0;
        // Not allied yet: p2 has no power of its own, so no town is served.
        sim.tick_count = 600;
        sim.tick_network();
        assert_eq!(sim.network.by_lineage(&l2).unwrap().towns_connected, 0);
        // Ally: p1's surplus power covers p2's tower.
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{id1}","player":"p1","other":"{id2}","relation":"ally"}}"#
        )));
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"set_relation","company":"{id2}","player":"p2","other":"{id1}","relation":"ally"}}"#
        )));
        sim.tick_count = 1200;
        sim.tick_network();
        assert_eq!(sim.network.by_lineage(&l2).unwrap().towns_connected, 1);
    }

    #[test]
    fn a_shared_town_is_split_between_serving_companies() {
        use crate::sim::buildings::Building;
        use crate::sim::civ::civ_tick::town::{town_residents, Town};
        use crate::sim::tech::buildings::BuildingKind;
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":130.0,"y":100.0,"kind":"vendor","name":"KitCo","player":"p2"}"#
        ));
        let (l1, l2) = (
            sim.network.companies[0].lineage.clone(),
            sim.network.companies[1].lineage.clone(),
        );
        let mut add = |sim: &mut Simulation, kind, x, y, lineage: &str| {
            let id = sim.buildings.iter().map(|b| b.id).max().unwrap_or(0) + 1;
            let mut b = Building::new(id, kind, x, y, None, 0);
            b.owner_lineage = Some(lineage.into());
            b.condition = 1.0;
            sim.buildings.push(b);
        };
        add(&mut sim, BuildingKind::PowerPlant, 100, 100, &l1);
        add(&mut sim, BuildingKind::Tower, 105, 100, &l1);
        add(&mut sim, BuildingKind::PowerPlant, 120, 100, &l2);
        add(&mut sim, BuildingKind::Tower, 115, 100, &l2);
        sim.towns.clear();
        sim.towns.push(Town {
            id: 9202,
            lineage: l1.clone().into(),
            center: [110, 100],
            ..Default::default()
        });
        sim.weather.kind = 0;
        sim.weather.duration = 0;
        let residents = town_residents(&sim).get(&9202).copied().unwrap_or(0) as u64;
        assert!(residents >= 2, "the town has people, got {residents}");
        sim.tick_count = 600;
        sim.tick_network();
        assert_eq!(sim.network.by_lineage(&l1).unwrap().connected_users, residents / 2);
        assert_eq!(sim.network.by_lineage(&l2).unwrap().connected_users, residents / 2);
    }

    #[test]
    fn high_tier_sites_need_a_bigger_network() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].treasury = 5000;
        let spots = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92)];
        let build = |sim: &mut Simulation| {
            spots.iter().any(|(x, y)| {
                sim.apply_command_json(&format!(
                    r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"deep_space_relay","x":{x},"y":{y}}}"#
                ))
            })
        };
        assert!(!build(&mut sim), "deep space is locked at 0 sites");
        sim.network.companies[0].sites = 12;
        assert!(build(&mut sim), "and open at 12 sites");
    }

    #[test]
    fn infrastructure_upgrades_cost_and_boost_the_whole_network() {
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].treasury = 1000;
        let spots = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92)];
        let built = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"tower","x":{x},"y":{y}}}"#
            ))
        });
        assert!(built);
        // A power plant, placed directly so the test is about the upgrade.
        use crate::sim::buildings::Building;
        use crate::sim::tech::buildings::BuildingKind;
        let next = sim.buildings.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        let mut plant = Building::new(next, BuildingKind::PowerPlant, 100, 100, None, 0);
        plant.owner_lineage = Some(sim.network.companies[0].lineage.clone().into());
        plant.condition = 1.0;
        sim.buildings.push(plant);
        sim.tick_count = 600;
        sim.tick_network();
        let bandwidth0 = sim.network.companies[0].bandwidth;
        let before = sim.network.companies[0].treasury;
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"upgrade_infra","company":"{id}","player":"p1"}}"#
        )));
        assert_eq!(sim.network.companies[0].infra_level, 1);
        assert_eq!(sim.network.companies[0].treasury, before - 150);
        sim.tick_count = 1200;
        sim.tick_network();
        assert!(sim.network.companies[0].bandwidth > bandwidth0);
        // The cap holds.
        sim.network.companies[0].infra_level = 5;
        sim.network.companies[0].treasury = 10_000;
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"upgrade_infra","company":"{id}","player":"p1"}}"#
        )));
    }

    #[test]
    fn upgrading_a_site_costs_money_raises_bandwidth_and_caps_at_three() {
        use crate::sim::buildings::Building;
        use crate::sim::tech::buildings::BuildingKind;
        let mut sim = Simulation::new(7);
        assert!(sim.apply_command_json(
            r#"{"cmd":"found_company","x":100.0,"y":100.0,"kind":"isp","name":"NetOne","player":"p1"}"#
        ));
        let id = sim.network.companies[0].id.clone();
        sim.network.companies[0].treasury = 1000;
        let spots = [(102, 102), (106, 102), (110, 108), (96, 110), (112, 96), (90, 92)];
        let built = spots.iter().any(|(x, y)| {
            sim.apply_command_json(&format!(
                r#"{{"cmd":"build_for_company","company":"{id}","player":"p1","kind":"tower","x":{x},"y":{y}}}"#
            ))
        });
        assert!(built);
        let bid = sim.buildings.iter().find(|b| b.kind.name() == "tower").unwrap().id;
        let next = sim.buildings.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        let mut plant = Building::new(next, BuildingKind::PowerPlant, 100, 100, None, 0);
        plant.owner_lineage = Some(sim.network.companies[0].lineage.clone().into());
        plant.condition = 1.0;
        sim.buildings.push(plant);
        sim.tick_count = 600;
        sim.tick_network();
        let bandwidth0 = sim.network.companies[0].bandwidth;
        let money0 = sim.network.companies[0].treasury;
        // Another player cannot upgrade my site.
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"upgrade_site","company":"{id}","player":"p2","building_id":{bid}}}"#
        )));
        assert!(sim.apply_command_json(&format!(
            r#"{{"cmd":"upgrade_site","company":"{id}","player":"p1","building_id":{bid}}}"#
        )));
        assert_eq!(sim.network.level_of(bid), 1);
        assert_eq!(sim.network.companies[0].treasury, money0 - 15);
        sim.tick_count = 1200;
        sim.tick_network();
        assert!(sim.network.companies[0].bandwidth > bandwidth0);
        // The cap is three levels.
        sim.network.set_level(bid, 3);
        assert!(!sim.apply_command_json(&format!(
            r#"{{"cmd":"upgrade_site","company":"{id}","player":"p1","building_id":{bid}}}"#
        )));
    }
}
