use frontier::{
    campaign::{Campaign, END},
    network,
    world::{Country, ProvinceId, World},
};
use std::collections::HashSet;

#[test]
fn region_preserves_the_original_scenario_and_connects_every_site() {
    let w = World::regional().unwrap();
    let local = World::kestrel().unwrap();
    assert_eq!(w.provinces().len(), 111);
    assert_eq!(w.depot(), local.depot());
    assert_eq!(w.objective(), local.objective());
    for province in local.provinces() {
        assert_eq!(w.province(province.id), Some(province));
        for id in local.neighbors(province.id).unwrap() {
            assert!(w.neighbors(province.id).unwrap().contains(id));
        }
    }
    let repeated = World::regional().unwrap();
    assert_eq!(w.provinces(), repeated.provinces());
    let mut names = HashSet::new();
    for p in w.provinces() {
        assert!(names.insert(&p.name));
        assert_eq!(w.neighbors(p.id), repeated.neighbors(p.id));
        assert!(network::path(&w, w.depot(), p.id, 26).is_some());
    }
}

#[test]
fn a_regional_order_survives_reload_and_cannot_load_on_the_small_map() {
    let w = World::regional().unwrap();
    let mut g = Campaign::new(&w, 4, Country::Alder);
    let goal = ProvinceId(1104); // Southwest highlands, clear of the two Veyran patrols.
    g.order(&w, Country::Alder, 0, goal).unwrap();
    g.tick(&w);
    let save = g.encode();
    assert_eq!(Campaign::load(&w, &save).unwrap(), g);
    assert!(Campaign::load(&World::kestrel().unwrap(), &save).is_none());
    for _ in 1..END {
        g.tick(&w)
    }
    assert_eq!(g.units[0].at, goal);
}

// Exercise the production parser, graph validation and weighted router, never
// the small-map Voronoi builder. Keep bulk setup outside the route timer.
#[test]
#[ignore = "explicit release-mode graph stress test"]
fn stress_25000() {
    use std::{fmt::Write, time::Instant};
    const W: u32 = 250;
    const N: u32 = 25_000;
    let mut data = String::from(r#"{"depot":1,"objective":25000,"provinces":["#);
    for i in 0..N {
        if i > 0 {
            data.push(',');
        }
        write!(data,r#"{{"id":{},"name":"P{i}","center":[{},{}],"terrain":"plains","owner":"alder","controller":"alder"}}"#,i+1, i%W, i/W).unwrap();
    }
    data.push_str(r#"],"links":["#);
    for i in 1..N {
        if i % W != 0 {
            write!(data, "[{i},{}],", i + 1).unwrap();
        }
        if i >= W {
            write!(data, "[{},{}],", i + 1 - W, i + 1).unwrap();
        }
    }
    data.pop();
    data.push_str("]}");
    let world = World::from_json(&data).unwrap();
    assert_eq!(world.provinces().len(), N as usize);
    let start = Instant::now();
    let path = network::path(&world, ProvinceId(1), ProvinceId(N), 26).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(path.len(), 349);
    assert!(
        path.windows(2)
            .all(|p| world.neighbors(p[0]).unwrap().contains(&p[1]))
    );
    assert_eq!(network::hours(&world, &path), 696);
    println!("25,000 nodes, 49,650 links, 348 hops, 696 simulated hours, route search {elapsed:?}");
}
