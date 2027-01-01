use frontier::Game;
use frontier::world::{Country, ProvinceId, Terrain, World};
use serde_json::{Value, json};

fn scenario() -> Value {
    serde_json::from_str(include_str!("../scenarios/kestrel.json")).unwrap()
}

#[test]
fn kestrel_has_two_corridors_and_distinct_territorial_control() {
    let world = World::kestrel().unwrap();
    assert_eq!(world.provinces().len(), 12);
    assert_eq!(world.depot(), ProvinceId(100));
    assert_eq!(world.objective(), ProvinceId(300));
    for route in [
        [100, 110, 120, 130, 140, 150, 300],
        [100, 210, 220, 230, 240, 250, 300],
    ] {
        let path = route.map(ProvinceId);
        for edge in path.windows(2) {
            assert!(world.neighbors(edge[0]).unwrap().contains(&edge[1]));
            assert!(world.neighbors(edge[1]).unwrap().contains(&edge[0]));
        }
    }
    let junction = world.province(ProvinceId(130)).unwrap();
    assert_eq!(junction.owner, Country::Veyra);
    assert_eq!(junction.controller, Some(Country::Alder));
    let town = world.province(world.objective()).unwrap();
    assert_eq!(town.terrain, Terrain::Urban);
    assert_eq!(town.controller, None);
    assert!(world.province(ProvinceId(999)).is_none());
    assert!(world.neighbors(ProvinceId(999)).is_none());
}

#[test]
fn file_order_cannot_change_province_or_neighbor_order() {
    let mut reordered = scenario();
    reordered["provinces"].as_array_mut().unwrap().reverse();
    reordered["links"].as_array_mut().unwrap().reverse();
    let world = World::from_json(&reordered.to_string()).unwrap();
    let original = World::kestrel().unwrap();
    assert_eq!(world.provinces(), original.provinces());
    for province in world.provinces() {
        assert_eq!(
            world.neighbors(province.id),
            original.neighbors(province.id)
        );
    }
}

fn rejected(data: Value, reason: &str) {
    let error = World::from_json(&data.to_string()).unwrap_err();
    assert!(error.contains(reason), "expected {reason:?}, got {error:?}");
}

#[test]
fn rejects_duplicate_ids_and_broken_links() {
    let mut duplicate = scenario();
    duplicate["provinces"][1]["id"] = duplicate["provinces"][0]["id"].clone();
    rejected(duplicate, "duplicate province");
    for (link, reason) in [
        (json!([999, 110]), "unknown province"),
        (json!([110, 110]), "self-link"),
        (json!([110, 100]), "duplicate link"),
    ] {
        let mut data = scenario();
        data["links"].as_array_mut().unwrap().push(link);
        rejected(data, reason);
    }
}

#[test]
fn rejects_invalid_endpoints_and_province_metadata() {
    for (field, id, reason) in [
        ("depot", 999, "unknown province"),
        ("objective", 999, "unknown province"),
        ("objective", 100, "must be distinct"),
    ] {
        let mut data = scenario();
        data[field] = json!(id);
        rejected(data, reason);
    }
    for (field, value, reason) in [
        ("center", json!([2, 1]), "duplicate map center"),
        ("name", json!("  "), "no name"),
        ("terrain", json!("lava"), "unknown variant"),
        ("owner", json!("unknown"), "unknown variant"),
        ("controller", json!("unknown"), "unknown variant"),
    ] {
        let mut data = scenario();
        data["provinces"][0][field] = value;
        rejected(data, reason);
    }
}

#[test]
fn either_route_can_reach_town_but_cutting_both_is_invalid() {
    let mut both_cut = scenario();
    for cut in [json!([130, 140]), json!([230, 240])] {
        let mut one_cut = scenario();
        for data in [&mut one_cut, &mut both_cut] {
            data["links"]
                .as_array_mut()
                .unwrap()
                .retain(|edge| *edge != cut);
        }
        World::from_json(&one_cut.to_string()).expect("the other route still reaches town");
    }
    rejected(both_cut, "unreachable objective");
}

#[test]
fn legacy_save_needs_no_map_fields() {
    let legacy = r#"{"version":1,"seed":4,"hour":1,"route":[0,1],"eta":[6,12],"stock":[495,495],"points":[0,0],"shortage":[0,0],"orders":[[0,1,1]],"log":[[0,0]]}"#;
    let loaded = Game::load(legacy).expect("pre-map Kestrel save");
    assert_eq!(loaded.encode(), legacy);
}
