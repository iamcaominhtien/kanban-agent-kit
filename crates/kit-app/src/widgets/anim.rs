//! The motion table of the stylesheet (`design/spec/_shared.md`): every animation class with its
//! keyframes, duration, delay and easing, as constants the app and its tests read. With reduced
//! motion on, `seconds` is 0 for all of them (the stylesheet's `prefers-reduced-motion` rule sets
//! `animation: none`).

use super::motion;

/// How an animation eases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    /// `linear`
    Linear,
    /// `ease-in-out`
    EaseInOut,
    /// `cubic-bezier(.2,.8,.2,1)`
    Bezier,
    /// `steps(2,jump-none)`
    Steps,
}

impl Easing {
    /// The easing as the stylesheet writes it.
    pub fn css(self) -> &'static str {
        match self {
            Easing::Linear => "linear",
            Easing::EaseInOut => "ease-in-out",
            Easing::Bezier => "cubic-bezier(.2,.8,.2,1)",
            Easing::Steps => "steps(2,jump-none)",
        }
    }
}

/// One animation of the stylesheet.
#[derive(Clone, Copy, Debug)]
pub struct Anim {
    /// The CSS class that runs it (`nb-flame`).
    pub class: &'static str,
    /// The `@keyframes` name it plays (`nb-flick`).
    pub keyframes: &'static str,
    /// Duration of one run, in seconds.
    pub seconds: f32,
    /// Delay before the first run, in seconds.
    pub delay: f32,
    /// How it eases.
    pub easing: Easing,
    /// True for `infinite`, false for a single run (`both`).
    pub infinite: bool,
}

/// A number as the stylesheet writes it: `0.8` is `.8`, `12` is `12`.
fn css_num(v: f32) -> String {
    let s = format!("{v}");
    s.strip_prefix("0.").map_or(s.clone(), |r| format!(".{r}"))
}

impl Anim {
    /// The declaration as the stylesheet writes it, for the test that finds it there.
    pub fn declaration(&self) -> String {
        let delay = if self.delay > 0.0 {
            format!(" {}s", css_num(self.delay))
        } else {
            String::new()
        };
        format!(
            "animation:{} {}s {}{} {}",
            self.keyframes,
            css_num(self.seconds),
            self.easing.css(),
            delay,
            if self.infinite { "infinite" } else { "both" }
        )
    }

    /// The duration now: 0 when motion is reduced.
    pub fn duration(&self, ctx: &egui::Context) -> f32 {
        if motion::reduced(ctx) {
            0.0
        } else {
            self.seconds
        }
    }
}

/// A looping sticker animation.
const fn looping(
    class: &'static str,
    keyframes: &'static str,
    seconds: f32,
    delay: f32,
    easing: Easing,
) -> Anim {
    Anim {
        class,
        keyframes,
        seconds,
        delay,
        easing,
        infinite: true,
    }
}

/// A single run that ends in the final picture.
const fn once(class: &'static str, keyframes: &'static str, seconds: f32, delay: f32) -> Anim {
    Anim {
        class,
        keyframes,
        seconds,
        delay,
        easing: Easing::Bezier,
        infinite: false,
    }
}

/// `.nb-dots circle:nth-child(2)` and `(3)`: the three dots start 0, .15 and .3 s apart.
pub const DOT_DELAYS: [f32; 3] = [0.0, 0.15, 0.3];
/// `.late svg [class^=nb-]{animation-delay:2.3s}`: stickers that start late.
pub const LATE_DELAY: f32 = 2.3;

/// Every animation of the stylesheet, in its order.
pub const ANIMATIONS: [Anim; 19] = [
    looping("nb-flame", "nb-flick", 1.1, 0.0, Easing::EaseInOut),
    looping("nb-flame2", "nb-flick2", 0.8, 0.0, Easing::EaseInOut),
    looping("nb-rays", "nb-blink", 1.4, 0.0, Easing::Steps),
    looping("nb-spin-slow", "nb-rot", 12.0, 0.0, Easing::Linear),
    looping("nb-spin", "nb-rot", 1.0, 0.0, Easing::Linear),
    looping("nb-sway", "nb-sway", 3.0, 0.0, Easing::EaseInOut),
    looping("nb-tw", "nb-tw", 1.6, 0.0, Easing::EaseInOut),
    looping("nb-tw2", "nb-tw", 1.6, 0.8, Easing::EaseInOut),
    looping("nb-dots", "nb-dot", 1.2, 0.0, Easing::EaseInOut),
    looping("nb-live1", "nb-fade", 1.6, 0.0, Easing::EaseInOut),
    looping("nb-live2", "nb-fade", 1.6, 0.5, Easing::EaseInOut),
    looping("nb-needle", "nb-need", 3.0, 0.0, Easing::EaseInOut),
    looping("nb-hand", "nb-rot", 2.0, 0.0, Easing::Linear),
    looping("nb-gauge", "nb-gauge", 3.0, 0.0, Easing::Bezier),
    looping("nb-ring", "nb-ring", 3.0, 0.0, Easing::EaseInOut),
    once("fill", "nb-grow", 0.8, 0.0),
    once("bar", "nb-up", 0.7, 0.0),
    once("ringarc", "nb-ringdraw", 1.0, 1.1),
    looping("pulse", "nb-pulse", 1.6, 0.0, Easing::EaseInOut),
];

/// The animation of this class.
pub fn of(class: &str) -> Option<&'static Anim> {
    ANIMATIONS.iter().find(|a| a.class == class)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{screens, testing};

    fn css() -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/spec/_shared.md"),
        )
        .expect("_shared.md")
    }

    #[test]
    fn every_keyframe_name_of_the_stylesheet_has_an_animation() {
        let css = css();
        let mut names = Vec::new();
        for part in css.split("@keyframes ").skip(1) {
            let n: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            if !names.contains(&n) {
                names.push(n);
            }
        }
        assert_eq!(names.len(), 15, "the stylesheet's keyframes: {names:?}");
        for n in names {
            assert!(
                ANIMATIONS.iter().any(|a| a.keyframes == n),
                "no animation constant plays @keyframes {n}"
            );
        }
    }

    #[test]
    fn every_animation_is_declared_in_the_stylesheet_with_these_numbers() {
        let css = css();
        for a in ANIMATIONS {
            assert!(
                css.contains(&a.declaration()),
                "{}: `{}` is not in the stylesheet",
                a.class,
                a.declaration()
            );
        }
    }

    #[test]
    fn the_delays_of_the_stylesheet_are_constants() {
        let css = css();
        assert!(css.contains("animation-delay:.15s") && css.contains("animation-delay:.3s"));
        assert_eq!(DOT_DELAYS, [0.0, 0.15, 0.3]);
        assert!(css.contains("animation-delay:2.3s"));
        assert_eq!(LATE_DELAY, 2.3);
    }

    #[test]
    fn the_screens_constants_agree_with_the_table() {
        let secs = |c| of(c).unwrap().seconds;
        assert_eq!(secs("nb-flame"), screens::overview::FLAME_SECONDS);
        assert_eq!(secs("nb-flame2"), screens::overview::FLAME2_SECONDS);
        assert_eq!(secs("bar"), screens::overview::BAR_UP_SECONDS);
        assert_eq!(secs("ringarc"), screens::overview::RING_DRAW_SECONDS);
        assert_eq!(
            of("ringarc").unwrap().delay,
            screens::overview::RING_DRAW_DELAY_SECONDS
        );
        assert_eq!(secs("nb-live1"), screens::live::FADE_SECONDS);
        assert_eq!(
            of("nb-live2").unwrap().delay,
            screens::live::FADE_DELAY_SECONDS
        );
        assert_eq!(secs("nb-rays"), screens::loaded::RAYS_BLINK_SECONDS);
        assert_eq!(secs("fill"), crate::widgets::meter::GROW_SECONDS);
    }

    #[test]
    fn with_reduced_motion_every_duration_is_zero() {
        testing::with_ui(|ui| {
            motion::set_reduced(ui.ctx(), false);
            assert!(ANIMATIONS.iter().all(|a| a.duration(ui.ctx()) == a.seconds));
            motion::set_reduced(ui.ctx(), true);
            assert!(ANIMATIONS.iter().all(|a| a.duration(ui.ctx()) == 0.0));
            motion::set_reduced(ui.ctx(), false);
        });
    }
}
