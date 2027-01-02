//! Scenarios, historical campaigns, external mod validation, language switcher
//! and source license summary overlay (`[M]`).
use super::*;
use frontier::content::{self, ValidationReport};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LaunchTarget {
    KestrelLocal,
    KestrelRegional,
    ThreeValleys,
    SkerryStrait,
    ThreeValleysIntel,
    Narvik1940,
    Meuse1940,
    ExampleOrCustomMod,
}

#[derive(Default)]
pub(super) struct ContentOverlay {
    pub open: bool,
    pub long_mode: bool,
    pub last_status: Option<(bool, String, Vec<String>)>,
}

impl ContentOverlay {
    pub fn record_report(&mut self, f: &Type, report: &ValidationReport, ok_detail: &str) {
        if report.has_errors() {
            let count = report.issues.len().to_string();
            let lines: Vec<String> = report
                .issues
                .iter()
                .take(5)
                .map(|i| {
                    let s = i.to_string();
                    if s.chars().count() > 64 {
                        let cut: String = s.chars().take(61).collect();
                        format!("{cut}...")
                    } else {
                        s
                    }
                })
                .collect();
            self.last_status = Some((
                false,
                f.fmt("content.validate_err", &[("count", &count)]),
                lines,
            ));
        } else {
            let count = report.checks_passed.to_string();
            self.last_status = Some((
                true,
                f.fmt("content.validate_ok", &[("count", &count)]),
                vec![ok_detail.to_owned()],
            ));
        }
    }
}

pub(super) struct ContentAction {
    pub close: bool,
    pub launch: Option<LaunchTarget>,
    pub set_lang: Option<&'static str>,
    pub open_a11y: bool,
}

fn trim_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let head: String = s.chars().take(max.saturating_sub(3)).collect();
        format!("{head}...")
    }
}

pub(super) fn draw(
    state: &mut ContentOverlay,
    active: LaunchTarget,
    custom_mod_label: Option<&str>,
    f: &Type,
    m: Vec2,
) -> ContentAction {
    let mut act = ContentAction {
        close: false,
        launch: None,
        set_lang: None,
        open_a11y: false,
    };

    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.06, 0.08, 0.80));
    let frame = Rect::new(88., 38., 1104., 644.);
    fill(frame, PANEL);
    outline(frame, 2., BRASS);
    fill(Rect::new(90., 40., 1100., 76.), INK);

    text(&f.serif, f.tr("content.title"), 118., 79., 31, LIGHT);
    text(&f.body, f.tr("content.subtitle"), 118., 102., 13, DIM);
    let dur_lbl = if state.long_mode {
        f.tr("long.toggle_336")
    } else {
        f.tr("long.toggle_72")
    };
    if button(
        &f.bold,
        m,
        Rect::new(718., 59., 166., 38.),
        dur_lbl,
        state.long_mode,
    ) {
        state.long_mode = !state.long_mode;
    }
    if button(
        &f.bold,
        m,
        Rect::new(894., 59., 142., 38.),
        f.tr("a11y.btn"),
        false,
    ) {
        act.open_a11y = true;
        act.close = true;
        return act;
    }
    if button(
        &f.bold,
        m,
        Rect::new(1046., 59., 120., 38.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
    {
        act.close = true;
        return act;
    }

    // Left column: Scenarios & Mods.
    text(
        &f.bold,
        f.tr("content.section_scenarios"),
        114.,
        145.,
        13,
        BRASS,
    );
    let mod_title = custom_mod_label.unwrap_or("Baltic Corridor 1939 (Mod)");
    let rows: [(LaunchTarget, &str, &str, bool); 8] = [
        (
            LaunchTarget::KestrelLocal,
            "Kestrel Crossing (Local)",
            f.tr("content.kestrel_local_desc"),
            false,
        ),
        (
            LaunchTarget::KestrelRegional,
            "Kestrel Crossing (111 prov.)",
            f.tr("content.kestrel_region_desc"),
            false,
        ),
        (
            LaunchTarget::ThreeValleys,
            "Three Valleys (v5)",
            f.tr("content.three_valleys_desc"),
            false,
        ),
        (
            LaunchTarget::SkerryStrait,
            "Skerry Strait (v6)",
            f.tr("content.skerry_strait_desc"),
            false,
        ),
        (
            LaunchTarget::ThreeValleysIntel,
            "Three Valleys Intel (v7)",
            f.tr("content.three_valleys_intel_desc"),
            false,
        ),
        (
            LaunchTarget::Narvik1940,
            "Narvik 1940 (v7)",
            f.tr("content.narvik_desc"),
            true,
        ),
        (
            LaunchTarget::Meuse1940,
            "Meuse & Scheldt 1940 (v7)",
            f.tr("content.meuse_desc"),
            true,
        ),
        (
            LaunchTarget::ExampleOrCustomMod,
            mod_title,
            f.tr("content.baltic_desc"),
            true,
        ),
    ];

    for (i, (target, title, desc, featured)) in rows.into_iter().enumerate() {
        let y = 158. + i as f32 * 63.;
        let r = Rect::new(112., y, 588., 54.);
        let is_active = target == active;
        fill(r, INK);
        outline(
            r,
            if is_active { 1.8 } else { 1.0 },
            if is_active {
                BRASS
            } else if featured {
                0x5a7f82
            } else {
                0x3e5457
            },
        );
        text(
            &f.bold,
            title,
            126.,
            y + 22.,
            15,
            if is_active {
                BRASS
            } else if featured {
                GREEN
            } else {
                LIGHT
            },
        );
        text(&f.body, &trim_chars(desc, 68), 126., y + 43., 12, DIM);
        let btn_lbl = if is_active {
            f.tr("content.active")
        } else {
            f.tr("content.launch")
        };
        if button(
            &f.bold,
            m,
            Rect::new(592., y + 11., 94., 32.),
            btn_lbl,
            is_active,
        ) {
            if !is_active {
                act.launch = Some(target);
            }
            act.close = true;
        }
    }

    // Right column: Language switcher.
    text(
        &f.bold,
        f.tr("content.section_language"),
        726.,
        145.,
        13,
        BRASS,
    );
    let cur_lang = f.loc.code();
    if button(
        &f.bold,
        m,
        Rect::new(726., 158., 210., 40.),
        "English (EN)",
        cur_lang == "en",
    ) {
        act.set_lang = Some("en");
    }
    if button(
        &f.bold,
        m,
        Rect::new(948., 158., 210., 40.),
        "Español (ES)",
        cur_lang == "es",
    ) {
        act.set_lang = Some("es");
    }

    // Right column: Live mod & asset validation.
    text(
        &f.bold,
        f.tr("content.section_validator"),
        726.,
        232.,
        13,
        BRASS,
    );
    if button(
        &f.bold,
        m,
        Rect::new(726., 246., 210., 36.),
        f.tr("content.validate_example"),
        false,
    ) {
        let mut rep = ValidationReport::default();
        match content::load_mod_pack(Path::new("mods/example_baltic_1939")) {
            Ok(_) => rep.checks_passed = 1,
            Err(r) => rep.merge(r),
        }
        state.record_report(f, &rep, "mods/example_baltic_1939/");
    }
    if button(
        &f.bold,
        m,
        Rect::new(948., 246., 210., 36.),
        f.tr("content.validate_workspace"),
        false,
    ) {
        let rep = content::validate_workspace_all(Path::new("."));
        state.record_report(
            f,
            &rep,
            "scenarios/ · assets/locales/ · assets/licenses.json",
        );
    }
    let vbox = Rect::new(726., 294., 432., 136.);
    fill(vbox, INK);
    outline(vbox, 1.0, 0x476065);
    if let Some((ok, head, lines)) = &state.last_status {
        text(
            &f.bold,
            &trim_chars(head, 56),
            740.,
            320.,
            13,
            if *ok { GREEN } else { RED },
        );
        for (idx, line_txt) in lines.iter().enumerate() {
            text(&f.body, line_txt, 740., 344. + idx as f32 * 18., 12, LIGHT);
        }
    } else {
        text(
            &f.body,
            &trim_chars(f.tr("content.no_mod"), 62),
            740.,
            326.,
            12,
            DIM,
        );
        text(
            &f.body,
            "CLI: cargo run --no-default-features --bin validate",
            740.,
            352.,
            12,
            DIM,
        );
    }

    // Right column: Source license manifest summary.
    text(
        &f.bold,
        f.tr("content.section_licenses"),
        726.,
        460.,
        13,
        BRASS,
    );
    let lic_box = Rect::new(726., 472., 432., 184.);
    fill(lic_box, INK);
    outline(lic_box, 1.0, 0x476065);
    if let Ok(manifest) = content::embedded_licenses() {
        let count_s = manifest.entries.len().to_string();
        text(
            &f.bold,
            &f.fmt("content.license_count", &[("count", &count_s)]),
            740.,
            496.,
            12,
            GREEN,
        );
        for (idx, entry) in manifest.entries.iter().take(7).enumerate() {
            let summary = format!("{} · {}", entry.path, entry.spdx);
            text(
                &f.body,
                &trim_chars(&summary, 58),
                740.,
                518. + idx as f32 * 17.,
                11,
                DIM,
            );
        }
        text(
            &f.body,
            "Full notices: THIRD_PARTY_NOTICES.md",
            740.,
            644.,
            11,
            LIGHT,
        );
    } else {
        text(
            &f.body,
            "Could not load embedded licenses.json",
            740.,
            500.,
            12,
            RED,
        );
    }

    act
}
