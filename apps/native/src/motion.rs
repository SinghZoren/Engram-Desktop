//! Hover transitions retain their current brightness when the pointer reverses.
use super::*;
use std::time::Instant;

struct Fade {
    at: Instant,
    from: f32,
    on: bool,
}
impl Fade {
    fn sample(&self, now: Instant) -> f32 {
        let seconds = if self.on { 0.145 } else { 0.205 };
        let t = (now.saturating_duration_since(self.at).as_secs_f32() / seconds).min(1.);
        let end = if self.on { 1. } else { 0. };
        end + (self.from - end) * (1. - t).powi(3)
    }
}

#[derive(Default)]
pub struct Hover(HashMap<SharedString, Fade>);
impl Hover {
    pub fn value(&self, id: &str) -> f32 {
        self.0.get(id).map_or(0., |f| f.sample(Instant::now()))
    }
    fn change(&mut self, id: SharedString, on: bool, animated: bool) {
        let from = if animated {
            self.value(&id)
        } else if on {
            1.
        } else {
            0.
        };
        self.0.insert(
            id,
            Fade {
                at: Instant::now(),
                from,
                on,
            },
        );
    }
    pub fn tick(&mut self, w: &Window) {
        let now = Instant::now();
        let mut active = false;
        self.0.retain(|_, f| {
            let value = f.sample(now);
            active |= value != if f.on { 1. } else { 0. };
            f.on || value > 0.
        });
        if active {
            w.request_animation_frame()
        }
    }
}
impl Ui {
    pub(super) fn interactive(
        &self,
        base: Div,
        id: impl Into<SharedString>,
        msg: Msg,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = id.into();
        base.id(id.clone())
            .cursor_pointer()
            .on_hover(cx.listener(move |ui, on: &bool, _, cx| {
                ui.hover
                    .change(id.clone(), *on, ui.motion && !cx.reduce_motion());
                cx.notify();
            }))
            .on_click(cx.listener(move |ui, _, w, cx| ui.dispatch(msg.clone(), w, cx)))
    }
}
#[cfg(test)]
mod tests {
    use super::{Duration, Fade, Hover, Instant};
    #[test]
    fn reversing_a_fade_keeps_the_current_value() {
        let at = Instant::now();
        let up = Fade {
            at,
            from: 0.,
            on: true,
        };
        let turn = at + Duration::from_millis(47);
        let level = up.sample(turn);
        assert!((0.0..1.0).contains(&level));
        let down = Fade {
            at: turn,
            from: level,
            on: false,
        };
        assert_eq!(level, down.sample(turn));
        assert_eq!(down.sample(turn + Duration::from_millis(220)), 0.);
        let mut no_motion = Hover::default();
        no_motion.change("tab".into(), true, false);
        assert_eq!(no_motion.value("tab"), 1.);
    }
}
