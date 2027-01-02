//! Headless content, localization, license manifest and mod pack validator CLI.
//! Reports errors in `file:line:col: severity [CODE] (json_path): message` format.
use frontier::content::{
    validate_licenses_file, validate_locale_file, validate_mod_dir, validate_theater_file,
    validate_workspace_all, validate_world_file,
};
use frontier::locale::Locale;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

fn usage() {
    eprintln!(
        "Usage: validate [--mod <dir>] [--scenario <file>] [--locale <file>] [--licenses <file>]"
    );
}

fn is_world_scenario(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    val.as_object()
        .is_some_and(|obj| obj.contains_key("depot") && obj.contains_key("objective"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        let report = validate_workspace_all(Path::new("."));
        if report.has_errors() {
            eprintln!("{report}");
            return ExitCode::FAILURE;
        }
        println!(
            "PASS: {} workspace checks clean · 0 errors",
            report.checks_passed
        );
        return ExitCode::SUCCESS;
    }

    let mut i = 0;
    let mut checks = 0usize;
    while i < args.len() {
        let flag = args[i].as_str();
        let Some(val) = args.get(i + 1) else {
            usage();
            return ExitCode::FAILURE;
        };
        let path = Path::new(val);
        let res = match flag {
            "--mod" => validate_mod_dir(path).map(|m| {
                println!(
                    "PASS: mod '{}' ({}) · {} provinces · {} locales",
                    m.manifest.id,
                    m.manifest.version,
                    m.theater.provinces().len(),
                    m.locales.len()
                );
            }),
            "--scenario" => {
                if is_world_scenario(path) {
                    validate_world_file(path).map(|w| {
                        println!(
                            "PASS: world scenario · {} provinces · depot {} · objective {}",
                            w.provinces().len(),
                            w.depot().0,
                            w.objective().0
                        );
                    })
                } else {
                    validate_theater_file(path).map(|t| {
                        println!(
                            "PASS: scenario '{}' · {} countries · {} provinces",
                            t.name(),
                            t.countries().len(),
                            t.provinces().len()
                        );
                    })
                }
            }
            "--locale" => {
                let en = Locale::builtin("en").expect("built-in English locale");
                validate_locale_file(path, &en, false).map(|cat| {
                    println!(
                        "PASS: locale '{}' ({}) · {} keys",
                        cat.code,
                        cat.name,
                        cat.strings.len()
                    );
                })
            }
            "--licenses" => {
                let root = path.parent().unwrap_or_else(|| Path::new("."));
                validate_licenses_file(root, path, &[]).map(|m| {
                    println!("PASS: license manifest · {} entries", m.entries.len());
                })
            }
            _ => {
                usage();
                return ExitCode::FAILURE;
            }
        };
        if let Err(report) = res {
            eprintln!("{report}");
            return ExitCode::FAILURE;
        }
        checks += 1;
        i += 2;
    }
    if checks == 0 {
        usage();
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
