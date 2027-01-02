//! Step 21 regression suite: original historical scenarios, localization
//! catalogs, source license tracking, example mod pack, and bad content
//! diagnostics with exact `file:line:col` locations.
use frontier::content::{
    load_mod_pack, validate_licenses_file, validate_locale_str, validate_mod_dir,
    validate_theater_str, validate_workspace_all, validate_workspace_licenses, validate_world_str,
};
use frontier::diplomacy::{CountryId, DiplomaticCampaign, Theater, ai};
use frontier::locale::Locale;
use frontier::world::ProvinceId;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("www_step21_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn historical_scenarios_load_play_and_roundtrip() {
    let narvik = Theater::narvik_1940().expect("Narvik 1940 scenario must validate");
    assert_eq!(narvik.countries().len(), 3);
    assert!(narvik.has_maritime());
    assert!(narvik.sea_lanes().len() >= 5);
    assert!(narvik.ports().len() >= 8);
    assert_eq!(narvik.initial_alliances().len(), 1);
    assert_eq!(
        narvik.metadata().and_then(|m| m.historical_date.as_deref()),
        Some("1940-04-14")
    );
    assert_eq!(
        narvik.metadata().and_then(|m| m.license.as_deref()),
        Some("GPL-3.0-or-later")
    );

    let mut game = DiplomaticCampaign::new_intel(&narvik, 4, CountryId(1));
    assert_eq!(game.version, 7);
    assert!(game.are_allied(CountryId(1), CountryId(2)));
    assert!(game.at_war(CountryId(3), CountryId(1)));
    assert!(game.at_war(CountryId(3), CountryId(2)));
    // Initial merged coalition war: a single war pitting Germany vs Norway+Britain.
    assert_eq!(
        game.wars.len(),
        1,
        "allied war declarations must merge into one coalition war"
    );
    // Initial occupation in Narvik: Bjerkvik (310) and Ankenes (320) are owned by Norway (1) and controlled by Germany (3).
    assert_eq!(game.owner(ProvinceId(310)), CountryId(1));
    assert_eq!(game.controller(ProvinceId(310)), Some(CountryId(3)));
    assert_eq!(game.owner(ProvinceId(320)), CountryId(1));
    assert_eq!(game.controller(ProvinceId(320)), Some(CountryId(3)));

    for _ in 0..8 {
        for c in narvik.countries() {
            for act in ai::decide(&narvik, &game, c.id) {
                let _ = game.apply(&narvik, c.id, act);
            }
        }
        game.tick(&narvik);
    }
    let encoded = game.encode();
    let reloaded = DiplomaticCampaign::load(&narvik, &encoded).expect("Narvik v7 reload");
    assert_eq!(reloaded, game);
    let mut tampered = reloaded.clone();
    tampered.owners.insert(ProvinceId(310), CountryId(3));
    assert!(
        DiplomaticCampaign::load(&narvik, &tampered.encode()).is_none(),
        "tampered Narvik legal owner must be rejected"
    );

    let meuse = Theater::low_countries_1940().expect("Meuse & Scheldt 1940 scenario must validate");
    assert_eq!(meuse.countries().len(), 3);
    assert!(!meuse.has_maritime());
    assert_eq!(meuse.provinces().len(), 15);
    assert_eq!(meuse.initial_alliances().len(), 1);
    assert_eq!(
        meuse.metadata().and_then(|m| m.historical_date.as_deref()),
        Some("1940-05-10")
    );
    let mut mgame = DiplomaticCampaign::new_intel(&meuse, 4, CountryId(1));
    assert!(mgame.are_allied(CountryId(1), CountryId(2)));
    assert!(mgame.at_war(CountryId(3), CountryId(1)));
    assert!(mgame.at_war(CountryId(3), CountryId(2)));
    assert_eq!(mgame.wars.len(), 1);
    for _ in 0..8 {
        for c in meuse.countries() {
            for act in ai::decide(&meuse, &mgame, c.id) {
                let _ = mgame.apply(&meuse, c.id, act);
            }
        }
        mgame.tick(&meuse);
    }
    let menc = mgame.encode();
    assert_eq!(
        DiplomaticCampaign::load(&meuse, &menc).expect("Meuse v7 reload"),
        mgame
    );
}

#[test]
fn workspace_licenses_account_for_assets_and_reject_bad_entries() {
    let manifest =
        validate_workspace_licenses(Path::new(".")).expect("workspace licenses must be valid");
    for required in [
        "scenarios/kestrel.json",
        "scenarios/three_valleys.json",
        "scenarios/skerry_strait.json",
        "scenarios/narvik_1940.json",
        "scenarios/low_countries_1940.json",
        "assets/fonts/LiberationSans-Regular.ttf",
        "assets/fonts/LiberationSans-Bold.ttf",
        "assets/fonts/LiberationSerif-Bold.ttf",
        "assets/fonts/LICENSE.txt",
        "assets/locales/en.json",
        "assets/locales/es.json",
    ] {
        assert!(
            manifest.entries.iter().any(|e| e.path == required),
            "missing license manifest entry for {required}"
        );
    }

    let dir = temp_dir("bad_license");
    fs::write(dir.join("ok.txt"), "hello").unwrap();
    let bad_path = dir.join("licenses.json");
    let bad = json!({
        "entries": [
            {
                "id": "bad1",
                "name": "Missing Asset",
                "path": "does_not_exist.ttf",
                "source": "",
                "spdx": "Proprietary",
                "license_file": "missing-license.txt",
                "copyright": "Example",
                "notes": "bad fixture"
            },
            {
                "id": "ok1",
                "name": "Ok File",
                "path": "ok.txt",
                "source": "Original",
                "spdx": "GPL-3.0-or-later",
                "license_file": "ok.txt",
                "copyright": "Example",
                "notes": ""
            }
        ]
    });
    fs::write(&bad_path, serde_json::to_string_pretty(&bad).unwrap()).unwrap();
    let report =
        validate_licenses_file(&dir, &bad_path, &[]).expect_err("bad license manifest must fail");
    assert!(report.has_errors());
    assert!(
        report.issues.len() >= 3,
        "expected multiple license issues: {report}"
    );
    for issue in &report.issues {
        assert!(
            issue.line >= 1 && issue.column >= 1,
            "missing line:col in {issue}"
        );
        assert!(
            issue.file.contains("licenses.json"),
            "missing file in {issue}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn localization_catalogs_have_parity_and_reject_broken_locales() {
    let en = Locale::builtin("en").expect("built-in English locale");
    let es = Locale::builtin("es").expect("built-in Spanish locale");
    assert_eq!(Locale::available_builtin(), &["en", "es"]);
    assert_eq!(en.keys(), es.keys(), "en and es key sets must match 100%");
    for key in en.keys() {
        assert_eq!(
            Locale::placeholders(en.tr(key)),
            Locale::placeholders(es.tr(key)),
            "placeholder mismatch on key {key}"
        );
    }
    assert_eq!(
        en.fmt("bar.hour", &[("hour", "04"), ("end", "72")]),
        "HOUR  04   /   72"
    );
    assert_ne!(es.tr("bar.save"), en.tr("bar.save"));

    // Partial override falls back to English for unspecified keys.
    let partial_json = r#"{"code":"xx","name":"Partial","strings":{"bar.save":"Guardar"}}"#;
    let partial = Locale::from_json_with_fallback(partial_json, en.clone()).unwrap();
    assert_eq!(partial.tr("bar.save"), "Guardar");
    assert_eq!(partial.tr("bar.load"), en.tr("bar.load"));

    // Invalid JSON syntax reports line and column.
    let err_syntax = validate_locale_str(
        "broken.json",
        "{\n  \"code\": \"es\"\n  \"name\": \"bad\"\n}",
        &en,
        false,
    )
    .expect_err("syntax error must fail");
    assert!(err_syntax.issues[0].line >= 2 && err_syntax.issues[0].column >= 1);
    assert!(err_syntax.to_string().contains("broken.json:"));

    // Missing placeholder + empty string report exact line/col and json_path.
    let bad_locale = "{\n  \"code\": \"es\",\n  \"name\": \"Esp\",\n  \"strings\": {\n    \"bar.hour\": \"HORA SIN MARCADORES\",\n    \"bar.save\": \"   \"\n  }\n}";
    let err_sem = validate_locale_str("es_bad.json", bad_locale, &en, false)
        .expect_err("bad placeholder and empty translation must fail");
    assert!(
        err_sem.issues.len() >= 2,
        "expected >=2 locale issues: {err_sem}"
    );
    assert!(
        err_sem
            .issues
            .iter()
            .any(|i| i.json_path == "/strings/bar.hour" && i.line == 5),
        "expected line 5 for bar.hour: {err_sem}"
    );
    assert!(
        err_sem
            .issues
            .iter()
            .any(|i| i.json_path == "/strings/bar.save" && i.line == 6),
        "expected line 6 for bar.save: {err_sem}"
    );
}

#[test]
fn example_mod_pack_validates_plays_and_merges_locales() {
    let mod_dir = Path::new("mods/example_baltic_1939");
    let loaded = load_mod_pack(mod_dir).expect("example mod pack must validate cleanly");
    assert_eq!(loaded.manifest.id, "example_baltic_1939");
    assert_eq!(loaded.theater.name(), "Baltic Corridor 1939");
    assert!(loaded.locales.contains_key("en"));
    assert!(loaded.locales.contains_key("es"));

    let mut game =
        DiplomaticCampaign::new_intel(&loaded.theater, 4, loaded.theater.countries()[0].id);
    assert_eq!(game.version, 7);
    assert!(game.at_war(CountryId(3), CountryId(1)));
    assert!(!game.at_war(CountryId(2), CountryId(1)));
    for _ in 0..12 {
        for c in loaded.theater.countries() {
            for act in ai::decide(&loaded.theater, &game, c.id) {
                let _ = game.apply(&loaded.theater, c.id, act);
            }
        }
        game.tick(&loaded.theater);
    }
    let enc = game.encode();
    assert_eq!(DiplomaticCampaign::load(&loaded.theater, &enc), Some(game));

    let mut en = Locale::builtin("en").unwrap();
    en.merge_overrides(&loaded.locales["en"]);
    assert!(en.tr("mod.example_baltic_1939.title").contains("Baltic"));
}

#[test]
fn bad_content_reports_file_line_column_and_multiple_errors() {
    // 1. Bad JSON syntax.
    let bad_json = "{\n  \"name\": \"Oops\"\n  \"countries\": []\n}";
    let r1 = validate_theater_str("mods/bad/syntax.json", bad_json).unwrap_err();
    assert_eq!(r1.issues[0].file, "mods/bad/syntax.json");
    assert!(r1.issues[0].line >= 2 && r1.issues[0].column >= 1);

    // 2. Unknown field (deny_unknown_fields).
    let mut unknown: Value =
        serde_json::from_str(include_str!("../scenarios/three_valleys.json")).unwrap();
    unknown["bogus_field"] = json!(123);
    let r2 = validate_theater_str(
        "mods/bad/unknown.json",
        &serde_json::to_string_pretty(&unknown).unwrap(),
    )
    .unwrap_err();
    assert!(r2.issues[0].file == "mods/bad/unknown.json");
    assert!(r2.issues[0].line >= 1 && r2.issues[0].column >= 1);

    // 3. Multiple semantic errors collected in one pass.
    let mut broken: Value =
        serde_json::from_str(include_str!("../scenarios/three_valleys.json")).unwrap();
    broken["provinces"][1]["id"] = json!(100); // duplicate province ID
    broken["countries"][0]["depot"] = json!(200); // depot not owned by Alder
    broken["links"]
        .as_array_mut()
        .unwrap()
        .push(json!([999, 100])); // unknown province
    broken["initial_alliances"] = json!([{"name": "Pact", "members": [1, 2]}]);
    broken["initial_wars"] = json!([[1, 2]]); // war inside same initial alliance
    let pretty = serde_json::to_string_pretty(&broken).unwrap();
    let r3 = validate_theater_str("mods/bad/semantic.json", &pretty).unwrap_err();
    assert!(
        r3.issues.len() >= 4,
        "expected >=4 simultaneous semantic errors, got {}: {r3}",
        r3.issues.len()
    );
    for issue in &r3.issues {
        assert_eq!(issue.file, "mods/bad/semantic.json");
        assert!(
            issue.line >= 1 && issue.column >= 1,
            "missing line:col on {issue}"
        );
        assert!(!issue.json_path.is_empty(), "missing json_path on {issue}");
        assert!(!issue.code.is_empty(), "missing code on {issue}");
    }

    // 4. Broken Kestrel World JSON reports file:line:col.
    let mut bad_world: Value =
        serde_json::from_str(include_str!("../scenarios/kestrel.json")).unwrap();
    bad_world["links"]
        .as_array_mut()
        .unwrap()
        .push(json!([110, 110]));
    let r4 = validate_world_str(
        "bad_kestrel.json",
        &serde_json::to_string_pretty(&bad_world).unwrap(),
    )
    .unwrap_err();
    assert!(r4.issues[0].file == "bad_kestrel.json");
    assert!(r4.issues[0].line >= 1 && r4.issues[0].column >= 1);

    // 5. Bad mod pack: path traversal, missing locale, missing license file.
    let dir = temp_dir("bad_mod");
    let bad_mod_json = json!({
        "id": "bad_mod",
        "name": "Bad Mod",
        "version": "1.0.0",
        "author": "Tester",
        "license": "GPL-3.0-or-later",
        "scenario": "../secret.json",
        "locales": { "es": "locales/missing.json" },
        "licenses_file": "missing_licenses.json"
    });
    fs::write(
        dir.join("mod.json"),
        serde_json::to_string_pretty(&bad_mod_json).unwrap(),
    )
    .unwrap();
    let r5 = validate_mod_dir(&dir).unwrap_err();
    assert!(r5.issues.len() >= 3, "expected >=3 mod pack errors: {r5}");
    assert!(
        r5.issues
            .iter()
            .any(|i| i.json_path == "/scenario" && i.code == "MOD_PATH"),
        "expected path traversal diagnostic: {r5}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_validate_binary_checks_workspace_example_mod_and_bad_file() {
    let report = validate_workspace_all(Path::new("."));
    assert!(
        !report.has_errors(),
        "workspace validation failed:\n{report}"
    );

    let bin = env!("CARGO_BIN_EXE_validate");
    let ok_ws = Command::new(bin)
        .output()
        .expect("run validate on workspace");
    assert!(
        ok_ws.status.success(),
        "validate workspace failed: {}",
        String::from_utf8_lossy(&ok_ws.stderr)
    );

    let ok_mod = Command::new(bin)
        .args(["--mod", "mods/example_baltic_1939"])
        .output()
        .expect("run validate on example mod");
    assert!(
        ok_mod.status.success(),
        "validate example mod failed: {}",
        String::from_utf8_lossy(&ok_mod.stderr)
    );

    let ok_world = Command::new(bin)
        .args(["--scenario", "scenarios/kestrel.json"])
        .output()
        .expect("run validate on Kestrel world scenario");
    assert!(
        ok_world.status.success(),
        "validate kestrel.json failed: {}",
        String::from_utf8_lossy(&ok_world.stderr)
    );

    let dir = temp_dir("cli_bad");
    let bad_file = dir.join("broken_scenario.json");
    fs::write(
        &bad_file,
        "{\n  \"name\": \"Broken\"\n  \"countries\": []\n}",
    )
    .unwrap();
    let bad_out = Command::new(bin)
        .args(["--scenario", bad_file.to_str().unwrap()])
        .output()
        .expect("run validate on bad scenario");
    assert!(
        !bad_out.status.success(),
        "expected non-zero exit for broken file"
    );
    let stderr = String::from_utf8_lossy(&bad_out.stderr);
    assert!(
        stderr.contains("broken_scenario.json:"),
        "expected file:line:col in stderr, got: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}
