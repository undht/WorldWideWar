//! Accessibility settings, high-contrast/non-color toggles, text scale,
//! keyboard control guide, and first-session onboarding launcher (`[A]` / `[F2]`).
use super::*;
use frontier::accessibility::{AccessibilityPrefs, UiScale};

#[derive(Default)]
pub(super) struct A11yOverlay {
    pub open: bool,
    pub status: Option<(bool, String)>,
}

pub(super) struct A11yAction {
    pub close: bool,
    pub prefs_changed: Option<AccessibilityPrefs>,
    pub set_lang: Option<&'static str>,
    pub start_tutorial: bool,
}

pub(super) fn draw(state: &mut A11yOverlay, f: &Type, m: Vec2) -> A11yAction {
    let mut act = A11yAction {
        close: false,
        prefs_changed: None,
        set_lang: None,
        start_tutorial: false,
    };
    let mut prefs = a11y();

    draw_rectangle(0., 0., 1280., 720., Color::new(0.02, 0.05, 0.07, 0.84));
    let frame = Rect::new(88., 38., 1104., 644.);
    fill(frame, PANEL);
    outline(frame, if prefs.high_contrast { 3. } else { 2. }, BRASS);
    fill(Rect::new(90., 40., 1100., 76.), INK);

    text(&f.serif, f.tr("a11y.title"), 118., 78., 29, LIGHT);
    text(&f.body, f.tr("a11y.subtitle"), 118., 102., 13, DIM);
    if button(
        &f.bold,
        m,
        Rect::new(1046., 59., 120., 38.),
        f.tr("bar.close_esc"),
        false,
    ) || is_key_pressed(KeyCode::Escape)
        || is_key_pressed(KeyCode::A)
        || is_key_pressed(KeyCode::F2)
    {
        act.close = true;
        return act;
    }

    // Left column: Display & Accessibility controls.
    text(&f.bold, f.tr("a11y.scale"), 118., 152., 13, BRASS);
    for (i, sc) in [UiScale::Normal, UiScale::Large, UiScale::ExtraLarge]
        .into_iter()
        .enumerate()
    {
        let label = format!("{}%", sc.percent());
        if button(
            &f.bold,
            m,
            Rect::new(118. + i as f32 * 160., 168., 148., 44.),
            &label,
            prefs.scale == sc,
        ) {
            prefs.scale = sc;
            act.prefs_changed = Some(prefs);
        }
    }

    let hc_lbl = format!(
        "{}: {}",
        f.tr("a11y.high_contrast"),
        if prefs.high_contrast {
            f.tr("a11y.on")
        } else {
            f.tr("a11y.off")
        }
    );
    if button(
        &f.bold,
        m,
        Rect::new(118., 234., 468., 46.),
        &hc_lbl,
        prefs.high_contrast,
    ) {
        prefs.high_contrast = !prefs.high_contrast;
        act.prefs_changed = Some(prefs);
    }

    let nc_lbl = format!(
        "{}: {}",
        f.tr("a11y.non_color"),
        if prefs.non_color_cues {
            f.tr("a11y.on")
        } else {
            f.tr("a11y.off")
        }
    );
    if button(
        &f.bold,
        m,
        Rect::new(118., 294., 468., 46.),
        &nc_lbl,
        prefs.non_color_cues,
    ) {
        prefs.non_color_cues = !prefs.non_color_cues;
        act.prefs_changed = Some(prefs);
    }

    text(
        &f.bold,
        f.tr("content.section_language"),
        118.,
        376.,
        13,
        BRASS,
    );
    if button(
        &f.bold,
        m,
        Rect::new(118., 392., 228., 42.),
        "English (EN)",
        f.loc.code() == "en",
    ) {
        act.set_lang = Some("en");
    }
    if button(
        &f.bold,
        m,
        Rect::new(358., 392., 228., 42.),
        "Español (ES)",
        f.loc.code() == "es",
    ) {
        act.set_lang = Some("es");
    }

    if button(
        &f.bold,
        m,
        Rect::new(118., 462., 468., 44.),
        f.tr("a11y.save_prefs"),
        false,
    ) {
        let path = a11y_prefs_path();
        match prefs.save_to(&path) {
            Ok(()) => state.status = Some((true, f.tr("a11y.prefs_saved").to_owned())),
            Err(_) => state.status = Some((false, f.tr("a11y.prefs_err").to_owned())),
        }
    }
    if let Some((ok, msg)) = &state.status {
        text(&f.bold, msg, 118., 532., 13, if *ok { GREEN } else { RED });
    }

    let note_box = Rect::new(118., 556., 468., 96.);
    fill(note_box, INK);
    outline(note_box, 1.5, 0x476065);
    text(&f.bold, "NON-COLOR MAP LEGEND", 134., 580., 12, BRASS);
    text_fit(
        &f.body,
        "Pins: Circle = Own · Diamond = Ally · Triangle = Hostile",
        134.,
        604.,
        12,
        436.,
        LIGHT,
    );
    text_fit(
        &f.body,
        "Hatching = occupied/rival · [CUT]/[INT]/[ESC] on sea lanes.",
        134.,
        626.,
        12,
        436.,
        DIM,
    );

    // Right column: Keyboard guide + Onboarding checklist.
    text(&f.bold, f.tr("a11y.keyboard_title"), 626., 152., 13, BRASS);
    let kbox = Rect::new(626., 168., 536., 328.);
    fill(kbox, INK);
    outline(kbox, 1.5, 0x476065);
    let bindings = [
        ("Tab / Shift+Tab", "Cycle province selection (auto-pans)"),
        ("1–9 / [ / ]", "Select friendly brigade"),
        ("Enter / O", "Issue march order to selected province"),
        ("Backspace / X", "Cancel selected brigade's order"),
        ("Space / F", "Play/Pause · Toggle 6× speed"),
        ("Arrow keys", "Pan map camera"),
        ("= / - / 0 / Home", "Zoom in / out / Fit camera"),
        ("V", "Cycle Front / Supply / Terrain layers"),
        ("R / K", "Toggle Battle Reports / Save campaign"),
        ("P / D / N / I", "Front / Diplomacy / Air & Naval / Intel"),
        (
            "M / L / A or F2",
            "Scenarios & 336h / Language / Accessibility",
        ),
        ("F1 / Esc", "Open Supply Drill / Close active panel"),
    ];
    for (idx, (key, desc)) in bindings.iter().enumerate() {
        let y = 194. + idx as f32 * 25.;
        text_fit(&f.bold, key, 642., y, 12, 146., BRASS);
        text_fit(&f.body, desc, 796., y, 12, 352., LIGHT);
    }

    text(
        &f.bold,
        f.tr("a11y.onboarding_title"),
        626.,
        526.,
        13,
        BRASS,
    );
    let obox = Rect::new(626., 540., 536., 112.);
    fill(obox, INK);
    outline(obox, 1.5, 0x476065);
    text_fit(
        &f.body,
        "1. Open F1 Supply Drill (keyboard: 1 → Tab → Enter ×3).",
        642.,
        566.,
        12,
        504.,
        LIGHT,
    );
    text_fit(
        &f.body,
        "2. Check link capacity before advancing; toggle 336h in [M].",
        642.,
        588.,
        12,
        504.,
        DIM,
    );
    if button(
        &f.bold,
        m,
        Rect::new(642., 600., 260., 38.),
        f.tr("a11y.start_tutorial"),
        true,
    ) {
        act.start_tutorial = true;
        act.close = true;
    }

    act
}
