//! Headless multiplayer peer client for automated sync, reconnect, and
//! cross-platform mixed Windows/Linux verification sessions.
use frontier::diplomacy::{
    AirMissionKind, AirZone, CountryId, DiplomacyAction::*, SeaLaneId, Theater, UnitId,
};
use frontier::net::{ClientEvent, NetClient, canonical_digest};
use frontier::world::ProvinceId;
use std::fs;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

fn arg_val(args: &[String], name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    for i in 0..args.len() {
        if args[i] == name {
            return args.get(i + 1).cloned();
        }
        if let Some(rest) = args[i].strip_prefix(&prefix) {
            return Some(rest.to_owned());
        }
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn run_script(client: &mut NetClient, script: &str, hour: u32) {
    match (script, hour) {
        ("alder_demo", 0) => {
            let _ = client.submit_command(ProposeAlliance {
                target: CountryId(2),
            });
            let _ = client.submit_command(DeployRecon {
                target: ProvinceId(320),
            });
        }
        ("alder_demo", 1) => {
            let _ = client.submit_command(DeclareWar {
                target: CountryId(3),
            });
            let _ = client.submit_command(SetCoalitionFocus {
                target: Some(ProvinceId(340)),
            });
        }
        ("barrow_demo", 1) => {
            if let Some(prop) = client.game().alliance_proposals.first().map(|p| p.id) {
                let _ = client.submit_command(AcceptAlliance { proposal: prop });
            }
            let _ = client.submit_command(Move {
                unit: UnitId(21),
                target: ProvinceId(340),
            });
        }
        ("narvik_norway", 0) => {
            let _ = client.submit_command(SetCoalitionFocus {
                target: Some(ProvinceId(310)),
            });
            let _ = client.submit_command(DeployRecon {
                target: ProvinceId(300),
            });
            let _ = client.submit_command(Move {
                unit: UnitId(10),
                target: ProvinceId(310),
            });
        }
        ("narvik_britain", 0) => {
            let _ = client.submit_command(AssignEscorts {
                lane: SeaLaneId(2),
                count: 2,
            });
            let _ = client.submit_command(AssignAirMission {
                zone: AirZone::SeaLane(SeaLaneId(2)),
                kind: AirMissionKind::Recon,
                wings: 1,
            });
            let _ = client.submit_command(Move {
                unit: UnitId(21),
                target: ProvinceId(310),
            });
        }
        ("narvik_britain", 12) => {
            let _ = client.submit_command(AssignAirMission {
                zone: AirZone::Province(ProvinceId(300)),
                kind: AirMissionKind::CloseAirSupport,
                wings: 1,
            });
        }
        _ => {}
    }
}

fn wait_until_or_disconnect(
    client: &mut NetClient,
    theater: &Theater,
    script: &str,
    target_hour: u32,
    disconnect_at: Option<u32>,
) -> Result<(), String> {
    let mut last_scripted: Option<u32> = None;
    let deadline = Instant::now() + Duration::from_secs(60);
    while client.game().hour < target_hour {
        if Instant::now() >= deadline {
            return Err(format!(
                "timed out at H{} waiting for H{target_hour}",
                client.game().hour
            ));
        }
        let h = client.game().hour;
        if disconnect_at == Some(h) {
            return Ok(());
        }
        if last_scripted != Some(h) {
            run_script(client, script, h);
            last_scripted = Some(h);
        }
        let _ = client.send_ready(h);
        for ev in client.poll(theater) {
            if let ClientEvent::Disconnected(msg) = ev {
                if client.game().hour >= target_hour {
                    return Ok(());
                }
                return Err(format!(
                    "disconnected early at H{}: {msg}",
                    client.game().hour
                ));
            }
        }
        thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if has_flag(&args, "--help") || has_flag(&args, "-h") {
        println!(
            "Usage: mp_client --connect ADDR [--country ID] [--name STR] [--token STR] \
             [--script NAME] [--disconnect-at H] [--reconnect-after-ms MS] [--until-hour H] \
             [--dump-state PATH]"
        );
        return ExitCode::SUCCESS;
    }

    let Some(addr_str) = arg_val(&args, "--connect") else {
        eprintln!("Missing required --connect <host:port>");
        return ExitCode::FAILURE;
    };
    let addr: SocketAddr = match addr_str.parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Invalid --connect address '{addr_str}': {e}");
            return ExitCode::FAILURE;
        }
    };
    let country = arg_val(&args, "--country")
        .and_then(|s| s.parse::<u32>().ok())
        .map(CountryId);
    let name = arg_val(&args, "--name").unwrap_or_else(|| format!("Peer-{}", std::env::consts::OS));
    let token =
        arg_val(&args, "--token").unwrap_or_else(|| format!("tok-{name}-{}", std::process::id()));
    let script = arg_val(&args, "--script").unwrap_or_else(|| "none".into());
    let disconnect_at = arg_val(&args, "--disconnect-at").and_then(|s| s.parse::<u32>().ok());
    let reconnect_ms = arg_val(&args, "--reconnect-after-ms")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(400);
    let until_hour = arg_val(&args, "--until-hour")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(24);
    let dump_state = arg_val(&args, "--dump-state");

    let (mut client, theater) = match NetClient::connect(addr, &name, country, &token) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("Connect failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let assigned = client.assigned_country();
    let mut reconnected = client.reconnected();
    let mut total_resyncs = client.resync_count();
    let mut total_desyncs = client.desync_count();

    if let Some(cut_h) = disconnect_at
        && cut_h < until_hour
    {
        if let Err(e) =
            wait_until_or_disconnect(&mut client, &theater, &script, until_hour, Some(cut_h))
        {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
        if client.game().hour == cut_h {
            client.drop_connection();
            thread::sleep(Duration::from_millis(reconnect_ms));
            let (new_client, _) = match NetClient::connect(addr, &name, Some(assigned), &token) {
                Ok(pair) => pair,
                Err(e) => {
                    eprintln!("Reconnect failed: {e}");
                    return ExitCode::FAILURE;
                }
            };
            reconnected |= new_client.reconnected();
            total_resyncs += new_client.resync_count();
            total_desyncs += new_client.desync_count();
            client = new_client;
        }
    }

    if let Err(e) = wait_until_or_disconnect(&mut client, &theater, &script, until_hour, None) {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }

    total_resyncs += client.resync_count();
    total_desyncs += client.desync_count();
    let encoded = client.game().encode();
    let hash = canonical_digest(client.game());

    if let Some(path) = &dump_state
        && let Err(e) = fs::write(path, &encoded)
    {
        eprintln!("Failed to dump state to {path}: {e}");
        return ExitCode::FAILURE;
    }

    println!(
        "MP_DONE os={} country={} hour={} reconnected={} resyncs={} desyncs={} sha256={hash}",
        std::env::consts::OS,
        assigned.0,
        client.game().hour,
        reconnected,
        total_resyncs,
        total_desyncs
    );
    let _ = io::stdout().flush();
    ExitCode::SUCCESS
}
