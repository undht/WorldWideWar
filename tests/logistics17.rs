use frontier::{
    network::{self, Weather::*, field_capacity, field_deliver, field_path, weather},
    world::{
        Country::{self, Alder, Veyra},
        ProvinceId as Id, World,
    },
};
use std::collections::BTreeMap;

fn initial(world: &World) -> BTreeMap<Id, Option<Country>> {
    world
        .provinces()
        .iter()
        .map(|p| (p.id, p.controller))
        .collect()
}

#[test]
fn assaults_can_receive_supplies_but_cannot_supply_a_unit_beyond_the_front() {
    let w = World::kestrel().unwrap();
    let mut control = initial(&w);
    let enemy = Id(140);
    let beyond = Id(150);
    let mut stock = [20, 20];
    for controller in [Some(Veyra), None] {
        control.insert(enemy, controller);
        let deliveries = field_deliver(
            &w,
            0,
            4,
            &mut stock,
            &[(0, Alder, enemy), (1, Alder, beyond)],
            &control,
        );
        assert_eq!(deliveries[0].received, 5);
        assert_eq!(deliveries[1].received, 0);
        assert!(deliveries[1].path.is_empty());
        assert!(deliveries[1].reason.contains("Encircled"));
    }
    assert_eq!(stock, [10, 20]);
    control.insert(enemy, Some(Alder));
    assert_eq!(
        field_path(&w, Alder, beyond, 0, &control).unwrap(),
        [100, 110, 120, 130, 140, 150].map(Id)
    );
    assert!(field_path(&w, Alder, beyond, 22, &control).is_none());
    assert!(field_path(&w, Alder, beyond, 30, &control).is_some());
}

#[test]
fn a_friendly_bypass_supplies_the_front_during_an_enemy_cut_or_rail_closure() {
    let w = World::kestrel().unwrap();
    let mut control: BTreeMap<_, _> = w.provinces().iter().map(|p| (p.id, Some(Alder))).collect();
    let request = [(0, Alder, w.objective())];
    let mut stock = [30, 0];
    for (hour, bridge) in [(0, Some(Veyra)), (22, Some(Alder))] {
        control.insert(Id(140), bridge);
        let d = &field_deliver(&w, hour, 4, &mut stock, &request, &control)[0];
        assert_eq!(d.path, [100, 210, 220, 230, 240, 250, 300].map(Id));
        assert_eq!(d.received, 5);
        assert_eq!(d.extra_hours, 6);
    }
    assert_eq!(stock, [20, 0]);
}

#[test]
fn a_lost_or_contested_depot_cannot_supply_even_its_own_location() {
    let w = World::kestrel().unwrap();
    let mut control = initial(&w);
    let mut stock = [30, 30];
    for held in [None, Some(Alder)] {
        control.insert(Id(240), held);
        for at in [Id(240), Id(250)] {
            assert!(field_path(&w, Veyra, at, 0, &control).is_none());
            let d = &field_deliver(&w, 0, 4, &mut stock, &[(3, Veyra, at)], &control)[0];
            assert_eq!(d.received, 0);
            assert!(d.reason.contains("depot"));
        }
    }
    assert_eq!(stock, [30, 30]);
}

#[test]
fn six_hour_weather_windows_change_capacity_and_deliveries_but_never_open_closed_rail() {
    let w = World::kestrel().unwrap();
    let control = initial(&w);
    let mut stock = [0, 30];
    for (hour, condition, amount) in [(0, Clear, 5), (6, Rain, 4), (12, Storm, 2), (18, Clear, 5)] {
        assert_eq!(weather(hour, 4), condition);
        assert_eq!(weather(hour + 5, 4), condition);
        assert_eq!(field_capacity(Id(250), Id(300), hour, 4), amount);
        let d = &field_deliver(&w, hour, 4, &mut stock, &[(3, Veyra, Id(300))], &control)[0];
        assert_eq!(d.received, amount);
        if amount < 5 {
            assert!(d.reason.contains(&format!("{condition:?}")));
            assert!(d.reason.contains("250-300"));
        }
    }
    assert_eq!(stock, [0, 14]);
    assert_eq!(weather(0, 2), Storm);
    assert_eq!(field_capacity(Id(130), Id(140), 0, 10), 1);
    for seed in [0, 1, 2, 3, 4, u32::MAX] {
        assert_eq!(field_capacity(Id(130), Id(140), 22, seed), 0);
    }
}

#[test]
fn opposite_assaults_share_weather_limited_links_and_preserve_stocks() {
    let w = World::kestrel().unwrap();
    let mut control = initial(&w);
    control.insert(Id(300), Some(Veyra));
    let requests = [(0, Alder, Id(140)), (2, Veyra, Id(130))];
    for hour in [0, 6, 12, 22, 30] {
        let mut stock = [20, 20];
        let result = field_deliver(&w, hour, 4, &mut stock, &requests, &control);
        let cap = field_capacity(Id(130), Id(140), hour, 4);
        assert_eq!(result[0].received + result[1].received, cap);
        assert_eq!(stock, [20 - result[0].received, 20 - result[1].received]);
        let mut reversed = requests;
        reversed.reverse();
        let mut other = field_deliver(&w, hour, 4, &mut [20, 20], &reversed, &control);
        other.reverse();
        assert_eq!(result, other);
    }
    let old = network::deliver(&w, 12, 4, &mut [20, 20], &requests);
    assert_eq!(old[0].received + old[1].received, 7);
}

#[test]
fn regional_forecasts_and_shipments_agree_across_control_and_closure_boundaries() {
    let w = World::regional().unwrap();
    let control = initial(&w);
    for hour in [12, 22, 30] {
        for side in [Alder, Veyra] {
            for p in w.provinces() {
                let route = field_path(&w, side, p.id, hour, &control);
                let d = &field_deliver(&w, hour, 4, &mut [10, 10], &[(0, side, p.id)], &control)[0];
                assert_eq!(route.is_some(), d.received > 0);
                assert_eq!(route.unwrap_or_default(), d.path);
                assert!(d.path.windows(2).all(|edge| control[&edge[0]] == Some(side)
                    && field_capacity(edge[0], edge[1], hour, 4) >= d.received));
                assert!(!d.reason.is_empty() && d.reason.len() < 42, "{}", d.reason);
            }
        }
    }
}
