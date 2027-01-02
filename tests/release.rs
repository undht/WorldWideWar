//! Step 23 integration tests: long-campaign (336h/720h) stability & conservation,
//! v1–v7 save migration/backward compatibility, headless accessibility preferences
//! and keyboard cycling helpers, and extended multiplayer duration.
use frontier::{
    Game,
    accessibility::{AccessibilityPrefs, UiScale, cycle_sorted},
    campaign::Campaign,
    content,
    diplomacy::{DiplomaticCampaign, END, LONG_END, POLITICAL_CAP, Theater, ai},
    net::{AdvanceMode, NetClient, ScenarioId, ServerConfig, ServerHandle, canonical_digest},
    world::{Country, World},
};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("www_step23_{tag}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_ai_campaign(theater: &Theater, seed: u32, enable_intel: bool, end_hour: u32, save_at: u32) {
    let p0 = theater.countries()[0].id;
    let mut g = DiplomaticCampaign::new_with_duration(theater, seed, p0, enable_intel, end_hour);
    assert_eq!(g.end_hour, end_hour);

    let mut mid_saved: Option<String> = None;

    for h in 0..end_hour {
        let actors: Vec<_> = theater.countries().iter().map(|c| c.id).collect();
        for cid in actors {
            for act in ai::decide(theater, &g, cid) {
                let _ = g.apply(theater, cid, act);
            }
        }
        g.tick(theater);
        assert_eq!(g.hour, h + 1);

        // Invariants every checkpoint.
        if g.hour == 72 || g.hour == 168 || g.hour == 336 || g.hour == 720 || g.hour == end_hour {
            for u in &g.units {
                assert!(
                    u.strength <= 100,
                    "unit {:?} exceeded 100 strength: {}",
                    u.id,
                    u.strength
                );
                assert!(
                    theater.province(u.at).is_some(),
                    "unit {:?} at invalid province {:?}",
                    u.id,
                    u.at
                );
            }
            for (&cid, cs) in &g.countries {
                assert!(
                    cs.political <= POLITICAL_CAP,
                    "country {:?} exceeded POLITICAL_CAP: {}",
                    cid,
                    cs.political
                );
            }
            for p in theater.provinces() {
                assert!(theater.country(g.owner(p.id)).is_some());
                if let Some(ctrl) = g.controller(p.id) {
                    assert!(theater.country(ctrl).is_some());
                }
            }
            let war_ids: BTreeSet<_> = g.wars.keys().copied().collect();
            assert_eq!(war_ids.len(), g.wars.len());
            let al_ids: BTreeSet<_> = g.alliances.keys().copied().collect();
            assert_eq!(al_ids.len(), g.alliances.len());
            let ag_ids: BTreeSet<_> = g.trade_agreements.iter().map(|a| a.id).collect();
            assert_eq!(ag_ids.len(), g.trade_agreements.len());
            for ag in &g.trade_agreements {
                assert!(!g.at_war(ag.from, ag.to));
                assert!(!g.embargoed(ag.from, ag.to));
            }
            for tr in &g.truces {
                assert!(tr.until > g.hour, "expired truce remained at H{}", g.hour);
            }
            if let Some(intel) = &g.intel {
                for ci in intel.countries.values() {
                    for sweep in &ci.recon_sweeps {
                        assert!(
                            sweep.expires_hour > g.hour,
                            "expired recon sweep remained at H{}",
                            g.hour
                        );
                    }
                }
            }
        }

        if g.hour == save_at {
            let encoded = g.encode();
            let loaded = DiplomaticCampaign::load(theater, &encoded).unwrap_or_else(|| {
                panic!(
                    "mid-campaign reload failed at H{save_at} for {}",
                    theater.name()
                )
            });
            assert_eq!(loaded, g);
            assert_eq!(loaded.end_hour, end_hour);
            mid_saved = Some(encoded);
        }
    }

    assert_eq!(g.hour, end_hour);
    let end_encoded = g.encode();
    let end_hash = canonical_digest(&g);

    // Post-end tick is strictly a no-op.
    g.tick(theater);
    assert_eq!(g.hour, end_hour);
    assert_eq!(g.encode(), end_encoded);

    // Replay from mid-campaign save using the same final journal orders matches byte-for-byte.
    let mid_json = mid_saved.expect("mid-campaign save captured");
    let mut mid_game = DiplomaticCampaign::load(theater, &mid_json).unwrap();
    let mut late = g.orders.iter().filter(|o| o.hour >= save_at).peekable();
    for h in save_at..end_hour {
        while late.peek().is_some_and(|o| o.hour == h) {
            let rec = late.next().unwrap();
            mid_game
                .apply(theater, rec.actor, rec.action.clone())
                .unwrap();
        }
        mid_game.tick(theater);
    }
    assert_eq!(mid_game.encode(), end_encoded);
    assert_eq!(canonical_digest(&mid_game), end_hash);

    // Reject truncated end_hour (< hour), out-of-range end_hour, and hour > end_hour.
    let mut val_short: serde_json::Value = serde_json::from_str(&end_encoded).unwrap();
    val_short["end_hour"] = serde_json::json!(end_hour - 24);
    assert!(DiplomaticCampaign::load(theater, &val_short.to_string()).is_none());

    let mut val_small: serde_json::Value = serde_json::from_str(&end_encoded).unwrap();
    val_small["end_hour"] = serde_json::json!(12);
    assert!(DiplomaticCampaign::load(theater, &val_small.to_string()).is_none());

    let mut val_huge: serde_json::Value = serde_json::from_str(&end_encoded).unwrap();
    val_huge["end_hour"] = serde_json::json!(5000);
    assert!(DiplomaticCampaign::load(theater, &val_huge.to_string()).is_none());

    let mut val_past: serde_json::Value = serde_json::from_str(&end_encoded).unwrap();
    val_past["hour"] = serde_json::json!(end_hour + 1);
    assert!(DiplomaticCampaign::load(theater, &val_past.to_string()).is_none());

    // Reject tampered derived stock on long-campaign saves.
    let mut val_stock: serde_json::Value = serde_json::from_str(&end_encoded).unwrap();
    let first_key = val_stock["countries"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    let prev_stock = val_stock["countries"][&first_key]["stock"]
        .as_u64()
        .unwrap();
    val_stock["countries"][&first_key]["stock"] = serde_json::json!(prev_stock + 50);
    assert!(DiplomaticCampaign::load(theater, &val_stock.to_string()).is_none());
}

#[test]
fn long_campaign_336h_and_720h_stability_and_conservation() {
    let tv = Theater::three_valleys().unwrap();
    let skerry = Theater::skerry_strait().unwrap();
    let narvik = Theater::narvik_1940().unwrap();
    assert_eq!(tv.duration_hours(), END);
    assert_eq!(narvik.duration_hours(), END);

    // 336-hour (14-day) runs across v5, v6, v7 intel, and historical Narvik 1940.
    run_ai_campaign(&tv, 4, false, LONG_END, 168);
    run_ai_campaign(&skerry, 4, false, LONG_END, 168);
    run_ai_campaign(&tv, 4, true, LONG_END, 168);
    run_ai_campaign(&narvik, 4, true, LONG_END, 168);

    // 720-hour (30-day) stability runs on v7 campaigns.
    run_ai_campaign(&narvik, 7, true, 720, 360);
    run_ai_campaign(&tv, 9, true, 720, 360);
}

#[test]
fn save_migration_and_backward_compatibility_v1_through_v7() {
    // v1 classic
    let mut g1 = Game::new(1);
    g1.tick();
    assert_eq!(Game::load(&g1.encode()), Some(g1));

    // v2, v3, v4 (local + regional)
    let local = World::kestrel().unwrap();
    let region = World::regional().unwrap();
    for (world, g) in [
        (&local, Campaign::new(&local, 4, Country::Alder)),
        (&local, Campaign::strategy(&local, 4, Country::Alder)),
        (&local, Campaign::operations(&local, 4, Country::Alder)),
        (&region, Campaign::operations(&region, 4, Country::Alder)),
    ] {
        assert_eq!(Campaign::load(world, &g.encode()), Some(g));
    }

    // v5, v6, v7 default 72h saves omit `end_hour` and round-trip legacy JSON byte-identically.
    let tv = Theater::three_valleys().unwrap();
    let skerry = Theater::skerry_strait().unwrap();
    let narvik = Theater::narvik_1940().unwrap();
    for (theater, intel) in [(&tv, false), (&skerry, false), (&narvik, true)] {
        let p0 = theater.countries()[0].id;
        let g = if intel {
            DiplomaticCampaign::new_intel(theater, 4, p0)
        } else {
            DiplomaticCampaign::new(theater, 4, p0)
        };
        let encoded = g.encode();
        assert!(
            !encoded.contains("\"end_hour\""),
            "default 72h save must omit end_hour for {}",
            theater.name()
        );
        let reloaded = DiplomaticCampaign::load(theater, &encoded).unwrap();
        assert_eq!(reloaded.end_hour, END);
        assert_eq!(reloaded.encode(), encoded);
    }

    // v7 long save preserves explicit end_hour.
    let p0 = narvik.countries()[0].id;
    let long_g = DiplomaticCampaign::new_with_duration(&narvik, 4, p0, true, LONG_END);
    let long_enc = long_g.encode();
    assert!(long_enc.contains("\"end_hour\":336"));
    assert_eq!(
        DiplomaticCampaign::load(&narvik, &long_enc)
            .unwrap()
            .end_hour,
        LONG_END
    );

    // ScenarioMetadata::duration_hours validation.
    let base_raw = include_str!("../scenarios/three_valleys.json");
    let mut good: serde_json::Value = serde_json::from_str(base_raw).unwrap();
    good["metadata"] = serde_json::json!({ "id": "tv_long", "duration_hours": 336 });
    let loaded_good = content::validate_theater_str("tv_long.json", &good.to_string()).unwrap();
    assert_eq!(loaded_good.duration_hours(), 336);

    for bad_h in [12u32, 9999u32] {
        let mut bad: serde_json::Value = serde_json::from_str(base_raw).unwrap();
        bad["metadata"] = serde_json::json!({ "id": "tv_bad", "duration_hours": bad_h });
        let err = content::validate_theater_str("tv_bad.json", &bad.to_string()).unwrap_err();
        let text = err.to_string();
        assert!(
            text.contains("tv_bad.json:") && text.contains("duration_hours"),
            "expected file:line:col diagnostic mentioning duration_hours, got:\n{text}"
        );
    }
}

#[test]
fn accessibility_prefs_and_keyboard_navigation_contracts() {
    assert_eq!(UiScale::Normal.percent(), 100);
    assert_eq!(UiScale::Large.percent(), 115);
    assert_eq!(UiScale::ExtraLarge.percent(), 130);
    assert_eq!(UiScale::Normal.next(), UiScale::Large);
    assert_eq!(UiScale::Large.next(), UiScale::ExtraLarge);
    assert_eq!(UiScale::ExtraLarge.next(), UiScale::Normal);
    assert_eq!(UiScale::Normal.prev(), UiScale::ExtraLarge);
    assert_eq!(UiScale::from_cli("100"), Some(UiScale::Normal));
    assert_eq!(UiScale::from_cli("large"), Some(UiScale::Large));
    assert_eq!(UiScale::from_cli("130"), Some(UiScale::ExtraLarge));
    assert_eq!(UiScale::from_cli("xl"), Some(UiScale::ExtraLarge));
    assert_eq!(UiScale::from_cli("999"), None);

    let dir = temp_dir("a11y");
    let path = dir.join("www-accessibility.json");
    let prefs = AccessibilityPrefs {
        scale: UiScale::ExtraLarge,
        high_contrast: true,
        non_color_cues: true,
        keyboard_hints: true,
    };
    prefs.save_to(&path).unwrap();
    assert_eq!(AccessibilityPrefs::load_from(&path), Some(prefs));
    assert_eq!(
        AccessibilityPrefs::load_from(&dir.join("missing.json")),
        None
    );
    let _ = fs::remove_dir_all(&dir);

    let ids = [30u32, 10, 20, 20];
    assert_eq!(cycle_sorted(&ids, 10, true), Some(20));
    assert_eq!(cycle_sorted(&ids, 20, true), Some(30));
    assert_eq!(cycle_sorted(&ids, 30, true), Some(10));
    assert_eq!(cycle_sorted(&ids, 10, false), Some(30));
    assert_eq!(cycle_sorted(&ids, 99, true), Some(10));
    assert_eq!(cycle_sorted::<u32>(&[], 10, true), None);
}

#[test]
fn long_campaign_multiplayer_server_supports_extended_max_hour() {
    let srv = ServerHandle::spawn(ServerConfig {
        bind: "127.0.0.1:0".into(),
        scenario: ScenarioId::ThreeValleysIntel,
        seed: 4,
        intel: true,
        mode: AdvanceMode::Lockstep { min_humans: 1 },
        max_hour: 96,
        pause_on_disconnect: false,
    })
    .unwrap();
    let theater = ScenarioId::ThreeValleysIntel.load_theater().unwrap();
    let (mut client, _) = NetClient::connect(
        srv.addr(),
        "LongPeer",
        Some(theater.countries()[0].id),
        "tok-long",
    )
    .unwrap();
    assert_eq!(client.game().end_hour, 96);

    let deadline = Instant::now() + Duration::from_secs(20);
    while client.game().hour < 96 {
        assert!(
            Instant::now() < deadline,
            "timed out at H{}",
            client.game().hour
        );
        let h = client.game().hour;
        let _ = client.send_ready(h);
        let _ = client.poll(&theater);
        std::thread::sleep(Duration::from_millis(2));
    }
    let (srv_h, _srv_json, srv_hash) = srv.snapshot();
    assert_eq!(srv_h, 96);
    assert_eq!(client.game().hour, 96);
    assert_eq!(client.game().end_hour, 96);
    assert_eq!(canonical_digest(client.game()), srv_hash);
    srv.shutdown();
}
