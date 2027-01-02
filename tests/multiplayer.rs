//! Step 22 regression suite: deterministic networked commands, SHA-256 sync,
//! authority enforcement, abrupt disconnect + reconnect recovery, desync
//! self-healing, and dedicated server / mp_client multi-process session.
use frontier::diplomacy::{
    AirMissionKind, AirZone, CountryId, DiplomacyAction::*, SeaLaneId, UnitId,
};
use frontier::net::{
    AdvanceMode, ClientEvent, NetClient, ScenarioId, ServerConfig, ServerHandle, canonical_digest,
    sha256_hex,
};
use frontier::world::ProvinceId;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("www_step22_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn step_lockstep_both(
    c1: &mut NetClient,
    c2: &mut NetClient,
    t: &frontier::diplomacy::Theater,
    target_hour: u32,
) {
    let timeout = Duration::from_secs(10);
    let deadline = Instant::now() + timeout;
    while c1.game().hour < target_hour || c2.game().hour < target_hour {
        assert!(
            Instant::now() < deadline,
            "lockstep timed out waiting for H{target_hour} (c1=H{}, c2=H{})",
            c1.game().hour,
            c2.game().hour
        );
        let h1 = c1.game().hour;
        let h2 = c2.game().hour;
        if h1 < target_hour {
            let _ = c1.send_ready(h1);
        }
        if h2 < target_hour {
            let _ = c2.send_ready(h2);
        }
        let _ = c1.poll(t);
        let _ = c2.poll(t);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn sha256_matches_standard_test_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn two_clients_complete_synchronized_session_with_ai_and_authority_checks() {
    let srv = ServerHandle::spawn(ServerConfig {
        bind: "127.0.0.1:0".into(),
        scenario: ScenarioId::ThreeValleysIntel,
        seed: 4,
        intel: true,
        mode: AdvanceMode::Lockstep { min_humans: 2 },
        max_hour: 24,
        pause_on_disconnect: false,
    })
    .expect("spawn server");
    let addr = srv.addr();

    let (mut c1, theater) = NetClient::connect(addr, "AlderPlayer", Some(CountryId(1)), "tok-a")
        .expect("connect client A");
    let (mut c2, _) = NetClient::connect(addr, "BarrowPlayer", Some(CountryId(2)), "tok-b")
        .expect("connect client B");
    assert_eq!(c1.assigned_country(), CountryId(1));
    assert_eq!(c2.assigned_country(), CountryId(2));

    // Wrong token attempting to hijack Seat 1 must be rejected.
    let hijack = NetClient::connect(addr, "Intruder", Some(CountryId(1)), "tok-evil");
    assert!(hijack.is_err(), "seat hijacking with wrong token must fail");

    // Authority check: Client A cannot move Client B's unit.
    let bad_seq = c1
        .submit_command(Move {
            unit: UnitId(20),
            target: ProvinceId(240),
        })
        .expect("send illegal move");
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut saw_reject = false;
    while Instant::now() < deadline && !saw_reject {
        for ev in c1.poll(&theater) {
            if matches!(ev, ClientEvent::CommandRejected { seq, .. } if seq == bad_seq) {
                saw_reject = true;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        saw_reject,
        "expected CommandRejected for unauthorized unit move"
    );

    // H0: simultaneous commands (alliance, recon, war).
    c1.submit_command(ProposeAlliance {
        target: CountryId(2),
    })
    .unwrap();
    c1.submit_command(DeployRecon {
        target: ProvinceId(320),
    })
    .unwrap();
    c2.submit_command(Move {
        unit: UnitId(21),
        target: ProvinceId(340),
    })
    .unwrap();
    step_lockstep_both(&mut c1, &mut c2, &theater, 1);

    // Accept the alliance if proposed at H0, then declare war on Corva (AI).
    if let Some(prop) = c2.game().alliance_proposals.first().map(|p| p.id) {
        c2.submit_command(AcceptAlliance { proposal: prop })
            .unwrap();
    }
    c1.submit_command(DeclareWar {
        target: CountryId(3),
    })
    .unwrap();
    c1.submit_command(SetCoalitionFocus {
        target: Some(ProvinceId(340)),
    })
    .unwrap();
    step_lockstep_both(&mut c1, &mut c2, &theater, 20);

    let (srv_hour, srv_json, srv_hash) = srv.snapshot();
    assert_eq!(srv_hour, 20);
    assert_eq!(c1.game().encode(), srv_json, "client A drifted from server");
    assert_eq!(c2.game().encode(), srv_json, "client B drifted from server");
    assert_eq!(canonical_digest(c1.game()), srv_hash);
    assert_eq!(canonical_digest(c2.game()), srv_hash);
    assert_eq!(c1.desync_count(), 0);
    assert_eq!(c2.desync_count(), 0);
    assert!(c1.game().are_allied(CountryId(1), CountryId(2)));
    assert!(c1.game().at_war(CountryId(1), CountryId(3)));
    srv.shutdown();
}

#[test]
fn interrupted_client_reconnects_and_recovers_identical_canonical_state() {
    let srv = ServerHandle::spawn(ServerConfig {
        bind: "127.0.0.1:0".into(),
        scenario: ScenarioId::Narvik1940,
        seed: 4,
        intel: true,
        mode: AdvanceMode::Lockstep { min_humans: 2 },
        max_hour: 30,
        pause_on_disconnect: false,
    })
    .expect("spawn Narvik server");
    let addr = srv.addr();

    let (mut c1, theater) = NetClient::connect(addr, "NorwayHost", Some(CountryId(1)), "tok-no")
        .expect("connect Norway");
    let (mut c2, _) = NetClient::connect(addr, "BritainPeer", Some(CountryId(2)), "tok-uk")
        .expect("connect Britain");

    // H0 commands from both allies.
    c1.submit_command(SetCoalitionFocus {
        target: Some(ProvinceId(310)),
    })
    .unwrap();
    c1.submit_command(DeployRecon {
        target: ProvinceId(300),
    })
    .unwrap();
    c1.submit_command(Move {
        unit: UnitId(10),
        target: ProvinceId(310),
    })
    .unwrap();
    c2.submit_command(AssignEscorts {
        lane: SeaLaneId(2),
        count: 2,
    })
    .unwrap();
    c2.submit_command(AssignAirMission {
        zone: AirZone::SeaLane(SeaLaneId(2)),
        kind: AirMissionKind::Recon,
        wings: 1,
    })
    .unwrap();
    c2.submit_command(Move {
        unit: UnitId(21),
        target: ProvinceId(310),
    })
    .unwrap();

    step_lockstep_both(&mut c1, &mut c2, &theater, 8);
    assert_eq!(c1.game().encode(), c2.game().encode());

    // Abruptly disconnect Client B.
    c2.drop_connection();
    std::thread::sleep(Duration::from_millis(80));

    // Client A continues advancing alone through H16 with Seat 2 reserved for Britain.
    let deadline = Instant::now() + Duration::from_secs(10);
    while c1.game().hour < 16 {
        assert!(
            Instant::now() < deadline,
            "client A stalled after B dropped"
        );
        let h = c1.game().hour;
        let _ = c1.send_ready(h);
        let _ = c1.poll(&theater);
        std::thread::sleep(Duration::from_millis(5));
    }
    let (mid_h, mid_json, mid_hash) = srv.snapshot();
    assert_eq!(mid_h, 16);
    assert_eq!(c1.game().encode(), mid_json);
    assert_eq!(canonical_digest(c1.game()), mid_hash);

    // Reconnect Client B on a fresh TCP connection using its session token.
    let (mut c2_re, _) = NetClient::connect(addr, "BritainPeer", Some(CountryId(2)), "tok-uk")
        .expect("reconnect Britain");
    assert!(c2_re.reconnected(), "expected reconnected == true");
    assert_eq!(c2_re.assigned_country(), CountryId(2));
    assert_eq!(c2_re.game().hour, 16);
    assert_eq!(c2_re.game().encode(), mid_json);
    assert_eq!(canonical_digest(c2_re.game()), mid_hash);

    // Post-reconnect order from Britain, resume lockstep through H26.
    c2_re
        .submit_command(AssignAirMission {
            zone: AirZone::Province(ProvinceId(300)),
            kind: AirMissionKind::CloseAirSupport,
            wings: 1,
        })
        .unwrap();
    step_lockstep_both(&mut c1, &mut c2_re, &theater, 26);

    let (end_h, end_json, end_hash) = srv.snapshot();
    assert_eq!(end_h, 26);
    assert_eq!(c1.game().encode(), end_json);
    assert_eq!(c2_re.game().encode(), end_json);
    assert_eq!(canonical_digest(c1.game()), end_hash);
    assert_eq!(canonical_digest(c2_re.game()), end_hash);
    assert_eq!(c1.desync_count(), 0);
    assert_eq!(c2_re.desync_count(), 0);
    srv.shutdown();
}

#[test]
fn client_desync_is_detected_and_self_healed_via_resync() {
    let srv = ServerHandle::spawn(ServerConfig {
        bind: "127.0.0.1:0".into(),
        scenario: ScenarioId::ThreeValleysIntel,
        seed: 4,
        intel: true,
        mode: AdvanceMode::Lockstep { min_humans: 2 },
        max_hour: 16,
        pause_on_disconnect: false,
    })
    .expect("spawn server");
    let addr = srv.addr();

    let (mut c1, theater) = NetClient::connect(addr, "A", Some(CountryId(1)), "ta").unwrap();
    let (mut c2, _) = NetClient::connect(addr, "B", Some(CountryId(2)), "tb").unwrap();

    step_lockstep_both(&mut c1, &mut c2, &theater, 4);
    // Corrupt Client B's local stock to simulate a desync.
    c2.game_mut_for_test()
        .countries
        .get_mut(&CountryId(2))
        .unwrap()
        .stock += 77;

    step_lockstep_both(&mut c1, &mut c2, &theater, 6);
    let heal_deadline = Instant::now() + Duration::from_secs(3);
    while c2.resync_count() == 0 && Instant::now() < heal_deadline {
        let _ = c2.poll(&theater);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(c2.desync_count() >= 1, "expected desync detection");
    assert!(c2.resync_count() >= 1, "expected automatic resync recovery");

    step_lockstep_both(&mut c1, &mut c2, &theater, 10);
    let (_, srv_json, srv_hash) = srv.snapshot();
    assert_eq!(c1.game().encode(), srv_json);
    assert_eq!(c2.game().encode(), srv_json);
    assert_eq!(canonical_digest(c2.game()), srv_hash);
    srv.shutdown();
}

#[test]
fn dedicated_server_and_mp_client_binaries_complete_reconnect_session() {
    let dir = temp_dir("bins");
    let srv_dump = dir.join("srv.json");
    let c1_dump = dir.join("c1.json");
    let c2_dump = dir.join("c2.json");

    let srv_bin = env!("CARGO_BIN_EXE_server");
    let cli_bin = env!("CARGO_BIN_EXE_mp_client");

    let mut srv = Command::new(srv_bin)
        .args([
            "--bind",
            "127.0.0.1:0",
            "--scenario",
            "narvik_1940",
            "--seed",
            "4",
            "--mode",
            "lockstep",
            "--min-humans",
            "2",
            "--max-hour",
            "24",
            "--exit-at-end",
            "--dump-state",
            srv_dump.to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn server binary");

    let mut srv_stdout = BufReader::new(srv.stdout.take().unwrap());
    let mut ready_line = String::new();
    srv_stdout.read_line(&mut ready_line).unwrap();
    let addr = ready_line
        .split_whitespace()
        .nth(1)
        .expect("READY <addr> line")
        .to_owned();

    let c1 = Command::new(cli_bin)
        .args([
            "--connect",
            &addr,
            "--country",
            "1",
            "--name",
            "NorwayHost",
            "--token",
            "tok1",
            "--script",
            "narvik_norway",
            "--until-hour",
            "24",
            "--dump-state",
            c1_dump.to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn mp_client 1");

    let c2 = Command::new(cli_bin)
        .args([
            "--connect",
            &addr,
            "--country",
            "2",
            "--name",
            "BritainPeer",
            "--token",
            "tok2",
            "--script",
            "narvik_britain",
            "--disconnect-at",
            "8",
            "--reconnect-after-ms",
            "400",
            "--until-hour",
            "24",
            "--dump-state",
            c2_dump.to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn mp_client 2");

    let c1_out = c1.wait_with_output().unwrap();
    let c2_out = c2.wait_with_output().unwrap();
    if !c1_out.status.success() || !c2_out.status.success() {
        let _ = srv.kill();
        let _ = srv.wait();
        panic!(
            "client failed: c1={} ({}) c2={} ({})",
            c1_out.status,
            String::from_utf8_lossy(&c1_out.stdout),
            c2_out.status,
            String::from_utf8_lossy(&c2_out.stdout),
        );
    }
    let srv_status = srv.wait().unwrap();
    assert!(srv_status.success(), "server failed");

    let c2_stdout = String::from_utf8_lossy(&c2_out.stdout);
    assert!(
        c2_stdout.contains("reconnected=true"),
        "expected reconnect flag in c2 output: {c2_stdout}"
    );

    let s_json = fs::read_to_string(&srv_dump).unwrap();
    let c1_json = fs::read_to_string(&c1_dump).unwrap();
    let c2_json = fs::read_to_string(&c2_dump).unwrap();
    assert_eq!(c1_json, s_json, "client 1 dump differs from server");
    assert_eq!(c2_json, s_json, "client 2 dump differs from server");
    let _ = fs::remove_dir_all(&dir);
}
