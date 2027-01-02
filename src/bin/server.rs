//! Headless authoritative dedicated server for WorldWideWar multiplayer.
use frontier::net::{AdvanceMode, ScenarioId, ServerConfig, ServerHandle};
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if has_flag(&args, "--help") || has_flag(&args, "-h") {
        println!(
            "Usage: server [--bind ADDR] [--scenario SLUG] [--seed N] [--mode realtime|lockstep] \
             [--min-humans N] [--ms-per-hour MS] [--max-hour H] [--pause-on-disconnect] \
             [--exit-at-end] [--dump-state PATH]"
        );
        return ExitCode::SUCCESS;
    }

    let bind = arg_val(&args, "--bind").unwrap_or_else(|| "127.0.0.1:7878".into());
    let scenario_slug =
        arg_val(&args, "--scenario").unwrap_or_else(|| "three_valleys_intel".into());
    let Some(scenario) = ScenarioId::from_slug(&scenario_slug) else {
        eprintln!(
            "Unknown scenario '{scenario_slug}' (use: three_valleys, three_valleys_intel, skerry_strait, narvik_1940, low_countries_1940)"
        );
        return ExitCode::FAILURE;
    };
    let seed: u32 = match arg_val(&args, "--seed").map(|s| s.parse()).transpose() {
        Ok(v) => v.unwrap_or(4),
        Err(e) => {
            eprintln!("Invalid --seed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let max_hour: u32 = match arg_val(&args, "--max-hour").map(|s| s.parse()).transpose() {
        Ok(v) => v.unwrap_or(72),
        Err(e) => {
            eprintln!("Invalid --max-hour: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mode_name = arg_val(&args, "--mode").unwrap_or_else(|| "realtime".into());
    let mode = match mode_name.as_str() {
        "lockstep" => {
            let min_humans: usize = arg_val(&args, "--min-humans")
                .and_then(|s| s.parse().ok())
                .unwrap_or(2);
            AdvanceMode::Lockstep { min_humans }
        }
        "realtime" => {
            let base_ms_per_hour: u64 = arg_val(&args, "--ms-per-hour")
                .and_then(|s| s.parse().ok())
                .unwrap_or(1000);
            AdvanceMode::Realtime { base_ms_per_hour }
        }
        other => {
            eprintln!("Unknown --mode '{other}' (use: realtime, lockstep)");
            return ExitCode::FAILURE;
        }
    };
    let exit_at_end = has_flag(&args, "--exit-at-end");
    let pause_on_disconnect = has_flag(&args, "--pause-on-disconnect");
    let dump_state = arg_val(&args, "--dump-state");
    let intel = scenario.default_intel();

    let cfg = ServerConfig {
        bind,
        scenario,
        seed,
        intel,
        mode,
        max_hour,
        pause_on_disconnect,
    };
    let srv = match ServerHandle::spawn(cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Server failed to start: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!(
        "READY {} scenario={} seed={} mode={}",
        srv.addr(),
        scenario.slug(),
        seed,
        mode_name
    );
    let _ = io::stdout().flush();

    loop {
        let (hour, state_json, hash) = srv.snapshot();
        if exit_at_end && hour >= max_hour {
            if let Some(path) = &dump_state
                && let Err(e) = fs::write(path, &state_json)
            {
                eprintln!("Failed to dump state to {path}: {e}");
                srv.shutdown();
                return ExitCode::FAILURE;
            }
            // Brief grace period so final TickBundle flushes to peers before socket close.
            thread::sleep(Duration::from_millis(250));
            println!(
                "SERVER_DONE os={} hour={hour} sha256={hash}",
                std::env::consts::OS
            );
            let _ = io::stdout().flush();
            srv.shutdown();
            return ExitCode::SUCCESS;
        }
        thread::sleep(Duration::from_millis(50));
    }
}
