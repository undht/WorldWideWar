//! Deterministic v5 simulation tick: movement, allied supply, isolation,
//! multi-country coalition combat, trade execution, occupied production,
//! staff progress, political income and post-peace unit displacement.
use super::{
    CountryId, DiplomacyBattle, DiplomaticCampaign, END, POLITICAL_CAP, Theater, UnitId,
    scenario::canonical_link,
};
use crate::{
    network::{self, DEMAND, Delivery},
    world::{ProvinceId, Terrain},
};
use std::collections::{BTreeMap, BTreeSet};

const DEPOT_LIMIT: u32 = 10;

impl DiplomaticCampaign {
    /// Own depot must be controlled by `country`. Every departure province along
    /// the route must be controlled by `country` or an ally; the final
    /// destination may be hostile (active assault).
    pub fn supply_path(
        &self,
        theater: &Theater,
        country: CountryId,
        to: ProvinceId,
    ) -> Option<Vec<ProvinceId>> {
        let from = self.depot(country);
        if self.controller(from) != Some(country) {
            return None;
        }
        theater.route(
            from,
            to,
            |p| {
                self.controller(p)
                    .is_some_and(|c| self.are_allied(country, c))
            },
            |_| true,
        )
    }

    /// Trace the least costly supply corridor for `country` to `at`, returning
    /// the first non-allied province that must be reclaimed to reconnect supply.
    pub fn relief_target(
        &self,
        theater: &Theater,
        country: CountryId,
        at: ProvinceId,
    ) -> Option<ProvinceId> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;

        let depot = self.depot(country);
        theater.province(depot)?;
        theater.province(at)?;
        let hostile = |p: ProvinceId| {
            !self
                .controller(p)
                .is_some_and(|c| self.are_allied(country, c))
        };
        let depot_lost = self.controller(depot) != Some(country);
        let initial = (u32::from(depot_lost), 0u32, depot_lost.then_some(depot));
        let mut best = BTreeMap::from([(depot, initial)]);
        let mut queue = BinaryHeap::from([Reverse((initial, depot))]);
        while let Some(Reverse((cost, here))) = queue.pop() {
            if best[&here] != cost {
                continue;
            }
            let (cuts, hours, first) = cost;
            if here == at {
                return first;
            }
            for &next in theater.neighbors(here)? {
                let blocked = next != at && hostile(next);
                let candidate = (
                    cuts + u32::from(blocked),
                    hours + theater.travel_time(here, next),
                    first.or(blocked.then_some(next)),
                );
                if best.get(&next).is_none_or(|&known| candidate < known) {
                    best.insert(next, candidate);
                    queue.push(Reverse((candidate, next)));
                }
            }
        }
        None
    }

    fn plan_shipment(&self, theater: &Theater, country: CountryId, to: ProvinceId) -> Delivery {
        let from = self.depot(country);
        let blocked = |reason: &str| Delivery {
            reason: reason.into(),
            ..Delivery::default()
        };
        if self.controller(from) != Some(country) {
            return blocked("Encircled · depot lost");
        }
        let Some(normal) = theater.route(from, to, |_| true, |_| true) else {
            return blocked("No depot route");
        };
        let friendly_cut = normal.windows(2).any(|p| {
            !self
                .controller(p[0])
                .is_some_and(|c| self.are_allied(country, c))
        });
        if !friendly_cut {
            return Delivery {
                path: normal,
                ..Delivery::default()
            };
        }
        let Some(detour) = self.supply_path(theater, country, to) else {
            return blocked("Encircled · supply cut");
        };
        Delivery {
            extra_hours: theater
                .hours(&detour)
                .saturating_sub(theater.hours(&normal)),
            path: detour,
            reason: "Front cut · ".into(),
            received: 0,
        }
    }

    fn allocate_supply(
        &self,
        theater: &Theater,
        stocks: &mut BTreeMap<CountryId, u32>,
    ) -> BTreeMap<UnitId, Delivery> {
        let mut active: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.strength > 0)
            .map(|u| (u.id, u.owner, u.at))
            .collect();
        active.sort_unstable_by_key(|(id, _, _)| *id);

        let mut shipments: Vec<_> = active
            .iter()
            .map(|&(_, owner, at)| self.plan_shipment(theater, owner, at))
            .collect();

        let mut order: Vec<usize> = (0..active.len())
            .filter(|&i| !shipments[i].path.is_empty())
            .collect();

        if !order.is_empty() {
            let rotation = self.hour as usize / 2 % order.len();
            order.rotate_left(rotation);
            if self.hour % 2 == 1 {
                order.reverse();
            }

            let mut depot_left: BTreeMap<CountryId, u32> =
                self.countries.keys().map(|&c| (c, DEPOT_LIMIT)).collect();
            let mut available = BTreeMap::new();
            for d in &shipments {
                for p in d.path.windows(2) {
                    available
                        .entry(canonical_link(p[0], p[1]))
                        .or_insert_with(|| {
                            theater.field_capacity(p[0], p[1], self.hour, self.seed)
                        });
                }
            }

            for _ in 0..DEMAND {
                order.retain(|&i| {
                    let owner = active[i].1;
                    let d = &mut shipments[i];
                    let stock = stocks.get(&owner).copied().unwrap_or(0);
                    let cap_left = depot_left.get(&owner).copied().unwrap_or(0);
                    let failure = if stock == 0 {
                        Some("Depot empty".to_owned())
                    } else if cap_left == 0 {
                        Some("Depot at capacity".to_owned())
                    } else {
                        d.path
                            .windows(2)
                            .find(|p| available[&canonical_link(p[0], p[1])] == 0)
                            .map(|p| {
                                let (a, b) = canonical_link(p[0], p[1]);
                                let cap = theater.field_capacity(p[0], p[1], self.hour, self.seed);
                                if cap < theater.base_capacity(p[0], p[1], self.seed) {
                                    format!(
                                        "{:?} · {}-{} cap {cap}",
                                        network::weather(self.hour, self.seed),
                                        a.0,
                                        b.0
                                    )
                                } else {
                                    format!("{}-{} cap {cap}", a.0, b.0)
                                }
                            })
                    };
                    if let Some(reason) = failure {
                        d.reason.push_str(&reason);
                        return false;
                    }
                    *stocks.get_mut(&owner).unwrap() -= 1;
                    *depot_left.get_mut(&owner).unwrap() -= 1;
                    for p in d.path.windows(2) {
                        *available.get_mut(&canonical_link(p[0], p[1])).unwrap() -= 1;
                    }
                    d.received += 1;
                    true
                });
            }
            for i in order {
                let d = &mut shipments[i];
                if d.reason.is_empty() {
                    d.reason = "Supplied".into();
                } else {
                    d.reason.push_str("detour");
                }
            }
        }

        let mut result = BTreeMap::new();
        for u in &self.units {
            result.insert(u.id, Delivery::default());
        }
        for ((id, _, _), delivery) in active.into_iter().zip(shipments) {
            result.insert(id, delivery);
        }
        result
    }

    pub fn forecast(&self, theater: &Theater) -> BTreeMap<UnitId, Delivery> {
        let mut stocks: BTreeMap<CountryId, u32> =
            self.countries.iter().map(|(&c, s)| (c, s.stock)).collect();
        self.allocate_supply(theater, &mut stocks)
    }

    /// Move any living unit standing in now-illegal territory (e.g. returned
    /// province after peace or former ally after leaving an alliance) to its
    /// closest friendly or allied province, and cancel illegal marches.
    pub(crate) fn displace_illegal_units(&mut self, theater: &Theater) {
        self.units.sort_by_key(|u| u.id);
        let unit_ids: Vec<UnitId> = self.units.iter().map(|u| u.id).collect();
        for uid in unit_ids {
            let (owner, at, strength, path) = {
                let u = self.unit(uid).unwrap();
                (u.owner, u.at, u.strength, u.path.clone())
            };
            if strength == 0 {
                continue;
            }
            if !self.can_enter(owner, at) {
                let destination = self
                    .controllers
                    .iter()
                    .filter(|&(_, ctrl)| ctrl.is_some_and(|holder| self.are_allied(owner, holder)))
                    .filter_map(|(&prov, _)| {
                        theater
                            .route(at, prov, |_| true, |_| true)
                            .map(|route| (theater.hours(&route), prov))
                    })
                    .min()
                    .map(|(_, prov)| prov)
                    .unwrap_or_else(|| self.depot(owner));
                let u = self.units.iter_mut().find(|u| u.id == uid).unwrap();
                u.stop();
                u.at = destination;
                let code = theater
                    .units()
                    .iter()
                    .find(|s| s.id == uid)
                    .map_or("Unit", |s| s.code.as_str());
                let from_name = theater.province(at).map_or("?", |p| p.name.as_str());
                let to_name = theater
                    .province(destination)
                    .map_or("?", |p| p.name.as_str());
                self.messages.push(format!(
                    "H{} · {code} withdrew from {from_name} to {to_name} under treaty",
                    self.hour
                ));
            } else if path.iter().any(|&p| !self.can_enter(owner, p)) {
                let u = self.units.iter_mut().find(|u| u.id == uid).unwrap();
                u.stop();
            }
        }
    }

    /// Advance the v5 campaign by one hour in the documented deterministic order.
    pub fn tick(&mut self, theater: &Theater) {
        if self.hour >= END {
            return;
        }
        // 1. Canonical unit order.
        self.units.sort_by_key(|u| u.id);

        // 2. Advance marches, rechecking diplomatic legality before every step.
        let mut halts = Vec::new();
        for i in 0..self.units.len() {
            if self.units[i].strength == 0 {
                continue;
            }
            let Some(&next) = self.units[i].path.first() else {
                continue;
            };
            let owner = self.units[i].owner;
            if !self.can_enter(owner, next) {
                let uid = self.units[i].id;
                self.units[i].stop();
                halts.push((uid, next));
                continue;
            }
            self.units[i].remaining = self.units[i].remaining.saturating_sub(1);
            if self.units[i].remaining == 0 {
                let arrived = self.units[i].path.remove(0);
                self.units[i].at = arrived;
                if let Some(&after) = self.units[i].path.first() {
                    self.units[i].remaining = theater.travel_time(arrived, after);
                }
            }
        }
        for (uid, blocked) in halts {
            let code = theater
                .units()
                .iter()
                .find(|s| s.id == uid)
                .map_or("Unit", |s| s.code.as_str());
            let name = theater
                .province(blocked)
                .map_or("border", |p| p.name.as_str());
            self.messages.push(format!(
                "H{} · {code} halted at neutral border ({name})",
                self.hour
            ));
        }

        // 3. Allocate depot deliveries across all countries using previous control.
        let mut stocks: BTreeMap<CountryId, u32> =
            self.countries.iter().map(|(&c, s)| (c, s.stock)).collect();
        let deliveries = self.allocate_supply(theater, &mut stocks);
        for (c, stock) in stocks {
            self.countries.get_mut(&c).unwrap().stock = stock;
        }
        for u in &mut self.units {
            if let Some(delivery) = deliveries.get(&u.id) {
                if u.strength > 0 && delivery.received < DEMAND {
                    self.countries.get_mut(&u.owner).unwrap().shortages += 1;
                }
                u.supply = delivery.clone();
            }
        }

        // 4. Isolation counters and attrition (2 strength/h starting 3rd shift).
        for i in 0..self.units.len() {
            let u = &mut self.units[i];
            if u.strength == 0 {
                continue;
            }
            let code = theater
                .units()
                .iter()
                .find(|s| s.id == u.id)
                .map_or("Unit", |s| s.code.as_str());
            if u.supply.path.is_empty() {
                u.isolated += 1;
                let streak = u.isolated;
                let owner = u.owner;
                if streak == 1 {
                    self.messages
                        .push(format!("H{} · {code} encircled", self.hour + 1));
                }
                if streak > 2 {
                    let lost = u.strength.min(2);
                    u.strength -= lost;
                    if u.strength == 0 {
                        u.stop();
                    }
                    let cs = self.countries.get_mut(&owner).unwrap();
                    cs.attrition += lost;
                    cs.losses += lost;
                }
            } else if u.isolated > 0 {
                u.isolated = 0;
                self.messages
                    .push(format!("H{} · {code} reconnected", self.hour + 1));
            }
        }

        // 5. Coalition combat, retreats and occupation (owners never change here).
        self.resolve_combat(theater);

        // 6. Execute active trade agreements in ascending AgreementId order.
        self.tick_trade(theater);

        // 7. Industry (owned vs occupied yields), replacements, staff & politics.
        self.tick_economy_and_politics(theater);

        // 8. Advance hour and expire finished truces.
        self.hour += 1;
        let now = self.hour;
        self.truces.retain(|t| t.until > now);
    }

    fn resolve_combat(&mut self, theater: &Theater) {
        let mut sites: BTreeMap<ProvinceId, Vec<usize>> = BTreeMap::new();
        for (i, u) in self.units.iter().enumerate() {
            if u.strength > 0 {
                sites.entry(u.at).or_default().push(i);
            }
        }
        let unit_owners: Vec<CountryId> = self.units.iter().map(|u| u.owner).collect();
        let prior_control = self.controllers.clone();
        let mut fallback: BTreeMap<ProvinceId, CountryId> = BTreeMap::new();

        for (&site, ids) in &sites {
            let hostile_present = ids.iter().enumerate().any(|(a, &i)| {
                ids[a + 1..]
                    .iter()
                    .any(|&j| self.at_war(unit_owners[i], unit_owners[j]))
            });

            if !hostile_present {
                // Peaceful transit, liberation, or unopposed enemy occupation.
                let current_ctrl = self.controllers[&site];
                let site_owner = self.owners[&site];
                let allied_to_ctrl = current_ctrl.is_some_and(|holder| {
                    ids.iter().all(|&i| self.are_allied(unit_owners[i], holder))
                });
                if allied_to_ctrl {
                    continue;
                }
                let liberates = ids
                    .iter()
                    .any(|&i| self.are_allied(unit_owners[i], site_owner));
                let next_ctrl = if liberates {
                    Some(site_owner)
                } else {
                    // Pick occupying country among units hostile to the prior controller/owner.
                    let mut strength_by_country: BTreeMap<CountryId, u32> = BTreeMap::new();
                    for &i in ids {
                        let owner = unit_owners[i];
                        let eligible = match current_ctrl {
                            Some(holder) => self.at_war(owner, holder),
                            None => self.at_war(owner, site_owner),
                        };
                        if eligible {
                            *strength_by_country.entry(owner).or_insert(0) +=
                                self.units[i].strength;
                        }
                    }
                    strength_by_country
                        .into_iter()
                        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
                        .map(|(c, _)| c)
                };
                if let Some(new_ctrl) = next_ctrl
                    && current_ctrl != Some(new_ctrl)
                {
                    let cname = theater
                        .country(new_ctrl)
                        .map_or("Unknown", |c| c.name.as_str());
                    let pname = theater.province(site).map_or("?", |p| p.name.as_str());
                    let verb = if new_ctrl == site_owner {
                        "liberated"
                    } else {
                        "occupied"
                    };
                    self.messages
                        .push(format!("H{} · {cname} {verb} {pname}", self.hour + 1));
                    self.controllers.insert(site, Some(new_ctrl));
                }
                continue;
            }

            // Build mutually-allied combat factions. Faction key is lowest CountryId in coalition.
            let present_countries: BTreeSet<CountryId> =
                ids.iter().map(|&i| unit_owners[i]).collect();
            let mut faction_of: BTreeMap<CountryId, CountryId> = BTreeMap::new();
            for &c in &present_countries {
                let key = present_countries
                    .iter()
                    .copied()
                    .filter(|&other| self.are_allied(c, other))
                    .min()
                    .unwrap();
                faction_of.insert(c, key);
            }

            let mut country_power: BTreeMap<CountryId, u32> = BTreeMap::new();
            let mut country_bonuses: BTreeMap<CountryId, u32> = BTreeMap::new();
            let mut country_supplied: BTreeMap<CountryId, u32> = BTreeMap::new();
            let mut faction_power: BTreeMap<CountryId, u32> = BTreeMap::new();
            let mut faction_count: BTreeMap<CountryId, u32> = BTreeMap::new();
            let mut faction_members: BTreeMap<CountryId, BTreeSet<CountryId>> = BTreeMap::new();

            for &i in ids {
                let u = &self.units[i];
                let holding =
                    self.controllers[&site].is_some_and(|holder| self.are_allied(u.owner, holder));
                let bonus = self.countries[&u.owner].staff.bonus(u.id, holding);
                let total = u.power(holding) + bonus;
                let fkey = faction_of[&u.owner];
                *country_power.entry(u.owner).or_insert(0) += total;
                *country_bonuses.entry(u.owner).or_insert(0) += bonus;
                *country_supplied.entry(u.owner).or_insert(0) += u.supply.received;
                *faction_power.entry(fkey).or_insert(0) += total;
                *faction_count.entry(fkey).or_insert(0) += 1;
                faction_members.entry(fkey).or_default().insert(u.owner);
            }

            let max_power = faction_power.values().copied().max().unwrap_or(0);
            let top_factions: Vec<CountryId> = faction_power
                .iter()
                .filter(|&(_, &p)| p == max_power)
                .map(|(&f, _)| f)
                .collect();
            let victor_faction = if top_factions.len() == 1 {
                Some(top_factions[0])
            } else {
                None
            };

            let mut fight = DiplomacyBattle {
                hour: self.hour + 1,
                site,
                power: country_power.clone(),
                bonuses: country_bonuses,
                supplied: country_supplied,
                losses: BTreeMap::new(),
                control: None,
                retreats: Vec::new(),
            };

            for &i in ids {
                let owner = unit_owners[i];
                let my_faction = faction_of[&owner];
                let enemy_power: u32 = faction_power
                    .iter()
                    .filter(|&(&other_f, _)| {
                        other_f != my_faction
                            && faction_members[&other_f]
                                .iter()
                                .any(|&enemy_c| self.at_war(owner, enemy_c))
                    })
                    .map(|(_, &p)| p)
                    .sum();
                let lost = victor_faction.is_some_and(|v| v != my_faction);
                let count = faction_count[&my_faction];
                let damage = enemy_power.div_ceil(count * 2) + if lost { 6 } else { 0 };
                let depot = self.depot(owner);

                let before = self.units[i].strength;
                let after = before.saturating_sub(damage);
                self.units[i].strength = after;
                self.units[i].stop();

                if lost && after > 0 {
                    let has_supply = !self.units[i].supply.path.is_empty();
                    let escape = if has_supply {
                        theater
                            .neighbors(site)
                            .unwrap()
                            .iter()
                            .copied()
                            .filter(|&p| {
                                prior_control[&p]
                                    .is_some_and(|holder| self.are_allied(owner, holder))
                            })
                            .filter(|p| {
                                sites.get(p).is_none_or(|v| {
                                    v.iter().all(|&j| !self.at_war(owner, unit_owners[j]))
                                })
                            })
                            .filter(|p| {
                                fallback
                                    .get(p)
                                    .is_none_or(|&other| !self.at_war(owner, other))
                            })
                            .filter_map(|p| {
                                theater
                                    .route(p, depot, |_| true, |_| true)
                                    .map(|route| (theater.hours(&route), p))
                            })
                            .min()
                    } else {
                        None
                    };
                    if let Some((_, to)) = escape {
                        let uid = self.units[i].id;
                        self.units[i].at = to;
                        fallback.insert(to, owner);
                        fight.retreats.push((uid, to));
                    } else {
                        self.units[i].strength = 0;
                    }
                }
                let loss = before - self.units[i].strength;
                self.countries.get_mut(&owner).unwrap().losses += loss;
                *fight.losses.entry(owner).or_insert(0) += loss;
            }

            let survivors: Vec<CountryId> = ids
                .iter()
                .filter(|&&i| self.units[i].strength > 0 && self.units[i].at == site)
                .map(|&i| unit_owners[i])
                .collect();
            let still_hostile = survivors
                .iter()
                .enumerate()
                .any(|(a, &ca)| survivors[a + 1..].iter().any(|&cb| self.at_war(ca, cb)));

            fight.control = if survivors.is_empty() || still_hostile {
                None
            } else {
                let site_owner = self.owners[&site];
                if survivors.iter().any(|&c| self.are_allied(c, site_owner)) {
                    Some(site_owner)
                } else if let Some(prev) = prior_control[&site]
                    && survivors.contains(&prev)
                {
                    Some(prev)
                } else {
                    let unique_survivors: BTreeSet<CountryId> = survivors.into_iter().collect();
                    unique_survivors.into_iter().max_by(|a, b| {
                        let pa = country_power.get(a).copied().unwrap_or(0);
                        let pb = country_power.get(b).copied().unwrap_or(0);
                        pa.cmp(&pb).then_with(|| b.cmp(a))
                    })
                }
            };
            self.controllers.insert(site, fight.control);
            self.battles.push(fight);
        }
    }

    fn tick_trade(&mut self, theater: &Theater) {
        self.trade_agreements.sort_by_key(|a| a.id);
        let mut kept = Vec::with_capacity(self.trade_agreements.len());
        let agreements = std::mem::take(&mut self.trade_agreements);
        for mut ag in agreements {
            if self.at_war(ag.from, ag.to) || self.embargoed(ag.from, ag.to) {
                let a = theater.country(ag.from).map_or("?", |c| c.name.as_str());
                let b = theater.country(ag.to).map_or("?", |c| c.name.as_str());
                self.messages.push(format!(
                    "H{} · Trade between {a} and {b} cancelled by hostilities or embargo",
                    self.hour + 1
                ));
                continue;
            }
            if !self.has_trade_route(theater, ag.from, ag.to) {
                ag.last_status = "Interrupted · route cut".into();
                kept.push(ag);
                continue;
            }
            if self.good_stock(ag.from, ag.give_good) < ag.give_amount {
                ag.last_status = "Paused · exporter short".into();
                kept.push(ag);
                continue;
            }
            if self.good_stock(ag.to, ag.want_good) < ag.want_amount {
                ag.last_status = "Paused · importer short".into();
                kept.push(ag);
                continue;
            }
            self.sub_good(ag.from, ag.give_good, ag.give_amount);
            self.add_good(ag.to, ag.give_good, ag.give_amount);
            self.sub_good(ag.to, ag.want_good, ag.want_amount);
            self.add_good(ag.from, ag.want_good, ag.want_amount);
            ag.transfers += 1;
            ag.last_status = "Active".into();
            kept.push(ag);
        }
        self.trade_agreements = kept;
    }

    fn tick_economy_and_politics(&mut self, theater: &Theater) {
        let country_ids: Vec<CountryId> = self.countries.keys().copied().collect();
        for cid in country_ids {
            let mut owned_steel = 0u32;
            let mut owned_cloth = 0u32;
            let mut owned_held = 0u32;
            let mut occ_steel = 0u32;
            let mut occ_cloth = 0u32;

            for province in theater.provinces() {
                if self.controllers.get(&province.id) != Some(&Some(cid)) {
                    continue;
                }
                let is_owned = self.owners.get(&province.id) == Some(&cid);
                let (s, c) = match province.terrain {
                    Terrain::Plains => (1, 1),
                    Terrain::Hills => (1, 0),
                    Terrain::Forest => (0, 1),
                    Terrain::Urban => (0, 0),
                };
                if is_owned {
                    owned_held += 1;
                    owned_steel += s;
                    owned_cloth += c;
                } else {
                    occ_steel += s;
                    occ_cloth += c;
                }
            }
            let steel_yield = owned_steel + occ_steel / 2;
            let cloth_yield = owned_cloth + occ_cloth / 2;
            let recruits_yield = owned_held / 2;

            let depot = self.countries[&cid].depot;
            let holds_depot = self.controllers.get(&depot) == Some(&Some(cid));
            let factories = self.countries[&cid].factories;

            let wounded: Vec<(u32, u32, &mut u32)> = self
                .units
                .iter_mut()
                .filter(|u| u.owner == cid && (1..100).contains(&u.strength))
                .map(|u| (u.id.0, u.supply.received, &mut u.strength))
                .collect();

            let state = self.countries.get_mut(&cid).unwrap();
            state.industry.tick_custom(
                factories,
                steel_yield,
                cloth_yield,
                recruits_yield,
                wounded,
            );
            state.staff.tick();
            if holds_depot {
                state.political = (state.political + 1).min(POLITICAL_CAP);
            }
            state.requisition_cooldown = state.requisition_cooldown.saturating_sub(1);
        }
    }
}
