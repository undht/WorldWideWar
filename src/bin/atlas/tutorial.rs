//! A separate, replayable training campaign. No file I/O or live AI.
use super::*;

pub(super) const TAB: Rect = Rect::new(790., 16., 98., 36.);
const FORD: Id = Id(210);
const HOLLOW: Id = Id(220);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Diagnose,
    Move,
    Ordered,
    Done,
}

pub(super) struct Lesson {
    desk: Desk,
    stage: Stage,
    hint: &'static str,
    started: f64,
    duration: u32,
}

impl Lesson {
    pub fn new(w: &World) -> Self {
        Self::at(w, get_time())
    }
    fn at(w: &World, now: f64) -> Self {
        let mut desk = Desk::new(w);
        desk.supply = true;
        desk.game = Campaign::new(w, 0, Country::Alder);
        desk.game.order(w, Country::Alder, 0, HOLLOW).unwrap();
        for _ in 0..7 {
            desk.game.tick(w)
        }
        desk.target = HOLLOW;
        Self {
            desk,
            stage: Stage::Diagnose,
            hint: "",
            started: now,
            duration: 0,
        }
    }

    fn answer(&mut self, correct: bool) {
        if correct {
            self.stage = Stage::Move;
            self.hint = "Select Willow Ford on the map.";
        } else {
            self.hint = "The depot has stock. Check link 210–220.";
        }
    }

    fn select(&mut self, id: Id) {
        if self.stage == Stage::Move {
            self.desk.target = id;
            self.hint = if id == FORD {
                "Ready. Issue the order."
            } else {
                "Choose Willow Ford (210), to the west."
            };
        }
    }

    fn act(&mut self, w: &World, now: f64) {
        let g = &mut self.desk.game;
        match self.stage {
            Stage::Move if self.desk.target == FORD => {
                g.order(w, g.player, 0, FORD).expect("open training route");
                self.hint = "Run the clock to check delivery.";
                self.stage = Stage::Ordered;
            }
            Stage::Ordered => {
                for _ in 0..2 {
                    g.tick(w)
                }
                if g.units[0].at == FORD
                    && g.units[..2]
                        .iter()
                        .all(|u| u.supply.received == network::DEMAND)
                {
                    self.stage = Stage::Done;
                    self.duration = (now - self.started).ceil() as u32;
                    self.hint = "Both brigades receive their full supply.";
                } else {
                    self.hint = "Still short. Retry the exercise.";
                }
            }
            _ => {}
        }
    }

    pub fn draw(&mut self, w: &World, a: &Atlas, f: &Type, paper: &Texture2D, m: Vec2) -> bool {
        let hover = on_map(m)
            .then(|| a.pick(self.desk.cam.unproject(m)))
            .flatten();
        if let Some(id) = hover
            && is_mouse_button_pressed(MouseButton::Left)
        {
            self.select(id)
        }
        let g = &self.desk.game;
        let supply = g.forecast(w);
        map::draw(w, a, &self.desk, f, paper, hover, &supply, None);
        fill(Rect::new(0., 0., 1280., 68.), INK);
        fill(Rect::new(944., 68., 336., 580.), PANEL);
        fill(Rect::new(0., 648., 1280., 72.), INK);
        text(&f.serif, "Field training", 24., 43., 30, LIGHT);
        text(
            &f.bold,
            &format!("SUPPLY DRILL     /     H{:02}     /     ALDER", g.hour),
            244.,
            40.,
            16,
            BRASS,
        );
        let done = self.stage == Stage::Done;
        let t = if done {
            self.duration
        } else {
            (get_time() - self.started) as u32
        };
        text(
            &f.bold,
            &format!("Time   {}:{:02}   /   5:00", t / 60, t % 60),
            826.,
            40.,
            17,
            LIGHT,
        );
        let exit = button(
            &f.bold,
            m,
            Rect::new(1100., 14., 159., 40.),
            "Exit tutorial",
            false,
        ) || is_key_pressed(KeyCode::Escape);
        let (step, title, lines) = match self.stage {
            Stage::Diagnose => (
                1,
                "Find the shortage",
                [
                    "Two brigades at Fern Hollow need",
                    "10 units per hour. The numbers on",
                    "the roads show hourly capacity.",
                ],
            ),
            Stage::Move => (
                2,
                "Split the demand",
                [
                    "Move A1 back to Willow Ford (210).",
                    "Only A2 will then need supplies",
                    "across the six-unit link.",
                ],
            ),
            Stage::Ordered => (
                3,
                "Check the result",
                [
                    "A1 will arrive at H09. Advance two",
                    "hours, then compare deliveries to",
                    "the five units each brigade needs.",
                ],
            ),
            Stage::Done => (
                3,
                "Supply restored",
                [
                    "A1 stops at Willow Ford. A2 draws",
                    "five of the six units that can pass",
                    "from there to Fern Hollow.",
                ],
            ),
        };
        text(
            &f.bold,
            &format!("LESSON    {step} / 3"),
            965.,
            106.,
            14,
            BRASS,
        );
        text(&f.serif, title, 965., 147., 28, LIGHT);
        for (i, s) in lines.iter().enumerate() {
            text(&f.body, s, 965., 181. + i as f32 * 22., 17, LIGHT)
        }
        for (i, d) in supply[..2].iter().enumerate() {
            let y = 255. + i as f32 * 44.;
            fill(Rect::new(964., y - 17., 296., 38.), INK);
            text(
                &f.bold,
                &format!("{}   {}", code(i), w.province(g.units[i].at).unwrap().name),
                976.,
                y + 7.,
                16,
                LIGHT,
            );
            text(
                &f.bold,
                &format!("{} / 5", d.received),
                1204.,
                y + 7.,
                16,
                if d.received < 5 { RED } else { GREEN },
            );
        }
        let label = |s: &str, y: f32| text(&f.bold, s, 965., y, 16, LIGHT);
        let choice = |s: &str, y: f32, on| button(&f.bold, m, Rect::new(964., y, 296., 44.), s, on);
        match self.stage {
            Stage::Diagnose => {
                label("What limits delivery?", 361.);
                if choice("[1] The link carries only six", 376., false)
                    || is_key_pressed(KeyCode::Key1)
                {
                    self.answer(true)
                }
                if choice("[2] The depot is empty", 428., false) || is_key_pressed(KeyCode::Key2) {
                    self.answer(false)
                }
            }
            Stage::Move | Stage::Ordered => {
                if self.stage == Stage::Move && is_key_pressed(KeyCode::Tab) {
                    self.select(FORD);
                }
                label("A1   /   1st Rifles", 369.);
                let ready = self.desk.target == FORD;
                if ready {
                    label("Fern Hollow   >   Willow Ford", 402.);
                    label("2 hours   /   Arrival H09", 429.);
                }
                let ordered = self.stage == Stage::Ordered;
                if choice(
                    if ordered {
                        "Run 2 hours [Enter]"
                    } else if ready {
                        "Issue order [Enter]"
                    } else {
                        "Select Willow Ford [Tab]"
                    },
                    505.,
                    ready,
                ) || is_key_pressed(KeyCode::Enter)
                {
                    self.act(w, get_time());
                }
            }
            Stage::Done => {
                label(
                    if t <= 300 {
                        "Five-minute target met."
                    } else {
                        "Solved. Try again for under 5 min."
                    },
                    368.,
                );
                label("In a campaign, open Supply to", 403.);
                label("trace a brigade's route to its depot.", 425.);
                if choice("Return to campaign [Enter]", 505., true)
                    || is_key_pressed(KeyCode::Enter)
                {
                    return true;
                }
            }
        }
        text(&f.body, self.hint, 964., 488., 15, BRASS);
        if choice("Retry [R]", 582., false) || is_key_pressed(KeyCode::R) {
            *self = Self::new(w)
        }
        text(
            &f.bold,
            &format!(
                "Wren Depot    /    {} units in reserve",
                self.desk.game.stock[0]
            ),
            24.,
            678.,
            17,
            BRASS,
        );
        text(
            &f.body,
            "Your main campaign is paused. Exit or press Esc to return without changing your orders or save.",
            24.,
            702.,
            16,
            LIGHT,
        );
        exit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drill_requires_diagnosis_and_confirmed_delivery() {
        let w = World::kestrel().unwrap();
        let mut l = Lesson::at(&w, 0.);
        assert_eq!(l.desk.game.forecast(&w)[0].received, 3);
        l.answer(false);
        l.select(FORD);
        l.act(&w, 3.);
        assert_eq!(l.stage, Stage::Diagnose);
        l.answer(true);
        l.select(w.objective());
        l.act(&w, 4.);
        assert_eq!(l.stage, Stage::Move);
        l.select(FORD);
        l.act(&w, 5.);
        assert_eq!(l.stage, Stage::Ordered);
        assert_eq!(l.desk.game.hour, 7);
        l.act(&w, 301.);
        assert_eq!(l.stage, Stage::Done);
        assert_eq!(l.duration, 301);
        let g = l.desk.game;
        assert_eq!(g.hour, 9);
        assert_eq!(Campaign::load(&w, &g.encode()), Some(g));
    }
}
