//! The keyboard and the mouse as one pad: which key or mouse button presses
//! what, and mouse movement turned into the right stick.
//!
//! `VICTORY_KEYMAP` picks the layout and changes single keys:
//! `pc` (the default) or `classic` (the older layout: I/J/K/L for the
//! right stick, Z/C for the triggers), then `Key=Target` entries, comma
//! separated: `VICTORY_KEYMAP=pc,Space=X,LShift=A,G=none`. A key given a
//! target loses the layout's own targets for it; `none` only takes them
//! away. Key and target names are in [`key`] and [`target`].
//!
//! The mouse (`VICTORY_MOUSE=0` leaves it out) is the right stick while it
//! is captured: a click in the title's window captures it (the cursor is
//! hidden and kept in the window), F1 lets it go and takes it again, and so
//! does the window losing focus. A console title has no mouse: it only
//! turns its camera as fast as the stick is pushed, so the stick is pushed
//! as far as the mouse moves fast. The title's own dead zone is skipped
//! (`VICTORY_MOUSE_DEAD_ZONE`, 0 to 0.9, default 0.2), the push follows the
//! speed by a curve (`VICTORY_MOUSE_CURVE`, default 0.5: the title's own
//! curve is commonly the square, which this undoes), full at 1500 pixels a
//! second times `VICTORY_MOUSE_SENS` (default 1). The speed is averaged
//! over `VICTORY_MOUSE_SMOOTH` ms (default 40), since the title reads the
//! pad once a frame. `VICTORY_MOUSE_INVERT=1` turns the vertical axis over.

use super::{
    A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};

/// Something the user presses: a virtual key (mouse buttons are virtual
/// keys 0x01 to 0x06) or a turn of the mouse wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Input {
    Key(u8),
    WheelUp,
    WheelDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// What an input does on the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Button(u32),
    LeftTrigger,
    RightTrigger,
    LeftStick(Dir),
    RightStick(Dir),
    /// The left stick pushed half as far: walking instead of running.
    Walk,
}

/// The mouse buttons, as virtual keys.
pub(super) const MOUSE_BUTTONS: [u8; 5] = [0x01, 0x02, 0x04, 0x05, 0x06];

/// How long a turn of the wheel holds its target down: the title reads the
/// pad once a frame (as rarely as every 100 ms), and a shorter press would
/// often fall between two frames.
pub(super) const WHEEL_HOLD_US: u64 = 150_000;

use Action::{Button, LeftStick, LeftTrigger, RightStick, RightTrigger, Walk};
use Dir::{Down, Left, Right, Up};
use Input::{Key, WheelDown, WheelUp};

/// The older layout, kept as it was (scripted keys use it too).
const CLASSIC: [(u8, Action); 24] = [
    (0x1B, Button(MENU)), // Esc
    (0x09, Button(VIEW)), // Tab
    (0x0D, Button(A)),    // Enter
    (0x08, Button(B)),    // Backspace
    (b'X', Button(X)),
    (b'Y', Button(Y)),
    (0x26, Button(UP)), // arrows
    (0x28, Button(DOWN)),
    (0x25, Button(LEFT)),
    (0x27, Button(RIGHT)),
    (b'Q', Button(LEFT_SHOULDER)),
    (b'E', Button(RIGHT_SHOULDER)),
    (b'F', Button(LEFT_STICK)),
    (b'H', Button(RIGHT_STICK)),
    (b'Z', LeftTrigger),
    (b'C', RightTrigger),
    (b'W', LeftStick(Up)),
    (b'S', LeftStick(Down)),
    (b'A', LeftStick(Left)),
    (b'D', LeftStick(Right)),
    (b'I', RightStick(Up)),
    (b'K', RightStick(Down)),
    (b'J', RightStick(Left)),
    (b'L', RightStick(Right)),
];

/// The layout of a PC action game: W/A/S/D and the mouse for the sticks,
/// the mouse buttons for the triggers. README lists it.
const PC: [(Input, Action); 31] = [
    (Key(b'W'), LeftStick(Up)),
    (Key(b'S'), LeftStick(Down)),
    (Key(b'A'), LeftStick(Left)),
    (Key(b'D'), LeftStick(Right)),
    (Key(0xA4), Walk),                   // left Alt
    (Key(0xA0), Button(LEFT_STICK)),     // left Shift: sprint, as L3 is in many titles
    (Key(0x01), RightTrigger),           // left mouse button
    (Key(0x02), LeftTrigger),            // right mouse button
    (Key(0x04), Button(RIGHT_STICK)),    // middle mouse button
    (Key(0x05), Button(LEFT_SHOULDER)),  // mouse back
    (Key(0x06), Button(RIGHT_SHOULDER)), // mouse forward
    (Key(b'V'), Button(RIGHT_STICK)),
    (Key(0x20), Button(A)), // Space
    (Key(0x0D), Button(A)), // Enter
    (Key(0xA2), Button(B)), // left Ctrl
    (Key(0x08), Button(B)), // Backspace
    (Key(b'R'), Button(X)),
    (Key(b'F'), Button(Y)),
    (Key(b'Q'), Button(LEFT_SHOULDER)),
    (Key(b'E'), Button(RIGHT_SHOULDER)),
    (Key(b'Z'), LeftTrigger),
    (Key(b'C'), RightTrigger),
    (Key(0x26), Button(UP)), // arrows
    (Key(0x28), Button(DOWN)),
    (Key(0x25), Button(LEFT)),
    (Key(0x27), Button(RIGHT)),
    (WheelUp, Button(UP)),
    (WheelDown, Button(DOWN)),
    (Key(0x1B), Button(MENU)), // Esc
    (Key(0x09), Button(VIEW)), // Tab
    (Key(b'M'), Button(VIEW)),
];

/// The pad button a key presses in the classic layout (scripted keys).
#[cfg_attr(not(all(windows, feature = "diagnostics")), allow(dead_code))]
pub(super) fn classic_button(vk: u8) -> Option<u32> {
    CLASSIC.iter().find_map(|&(key, action)| match action {
        Button(bit) if key == vk => Some(bit),
        _ => None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Keymap(Vec<(Input, Action)>);

impl Keymap {
    pub(super) fn classic() -> Keymap {
        Keymap(CLASSIC.iter().map(|&(vk, a)| (Key(vk), a)).collect())
    }

    pub(super) fn pc() -> Keymap {
        Keymap(PC.to_vec())
    }

    /// `VICTORY_KEYMAP`, the PC layout when unset; a wrong entry is logged
    /// and left out.
    pub(super) fn from_env() -> Keymap {
        let value = std::env::var("VICTORY_KEYMAP").unwrap_or_default();
        let (map, wrong) = Keymap::parse(&value);
        for entry in wrong {
            tracing::warn!(entry, "VICTORY_KEYMAP: entry not understood, left out");
        }
        tracing::info!(value, "keymap");
        map
    }

    /// The keymap `value` describes, and the entries it did not understand.
    pub(super) fn parse(value: &str) -> (Keymap, Vec<String>) {
        let mut entries = value
            .split([',', ';'])
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .peekable();
        let named = entries.peek().map(|e| e.to_ascii_lowercase());
        let base = match named.as_deref() {
            Some("classic") => Keymap::classic(),
            Some("pc") => Keymap::pc(),
            // No layout named: the entries change the PC one.
            _ => return Keymap::pc().with(entries),
        };
        entries.next();
        base.with(entries)
    }

    fn with<'a>(mut self, entries: impl Iterator<Item = &'a str>) -> (Keymap, Vec<String>) {
        let mut wrong = Vec::new();
        for entry in entries {
            let parsed = entry.split_once('=').and_then(|(k, t)| {
                let input = key(k.trim())?;
                let action = match t.trim().to_ascii_lowercase().as_str() {
                    "none" => None,
                    t => Some(target(t)?),
                };
                Some((input, action))
            });
            let Some((input, action)) = parsed else {
                wrong.push(entry.to_string());
                continue;
            };
            self.0.retain(|&(i, _)| i != input);
            self.0.extend(action.map(|a| (input, a)));
        }
        (self, wrong)
    }

    /// The pad that `held` inputs give, with the mouse's right stick
    /// (`look`) beside the keys' own.
    pub(super) fn pad(&self, held: impl Fn(Input) -> bool, look: (f32, f32)) -> PadState {
        let mut pad = PadState::default();
        let mut left = [0.0f32; 4];
        let mut right = [0.0f32; 4];
        let mut walk = false;
        for &(input, action) in &self.0 {
            if !held(input) {
                continue;
            }
            match action {
                Button(bit) => pad.buttons |= bit,
                LeftTrigger => pad.left_trigger = 1.0,
                RightTrigger => pad.right_trigger = 1.0,
                LeftStick(d) => left[d as usize] = 1.0,
                RightStick(d) => right[d as usize] = 1.0,
                Walk => walk = true,
            }
        }
        let stick = |s: [f32; 4], scale: f32| {
            let (x, y) = (
                s[Right as usize] - s[Left as usize],
                s[Up as usize] - s[Down as usize],
            );
            // Two keys at once go to the stick's rim, not past it.
            let length = x.hypot(y).max(1.0);
            (x / length * scale, y / length * scale)
        };
        (pad.left_x, pad.left_y) = stick(left, if walk { 0.5 } else { 1.0 });
        let (rx, ry) = stick(right, 1.0);
        let further = |a: f32, b: f32| if b.abs() > a.abs() { b } else { a };
        pad.right_x = further(rx, look.0);
        pad.right_y = further(ry, look.1);
        pad
    }
}

/// A key by name: a letter or digit, `Space`, `Enter`, `Esc`, `Tab`,
/// `Back`, `Up`, `Down`, `Left`, `Right`, `LShift`, `RShift`, `LCtrl`,
/// `RCtrl`, `LAlt`, `RAlt`, `CapsLock`, `F2` to `F12` (F1 is the mouse's),
/// `Mouse1` to `Mouse5` (left, right, middle, back, forward), `WheelUp`,
/// `WheelDown`, or a virtual key in hex (`0xC0`).
pub(super) fn key(name: &str) -> Option<Input> {
    let lower = name.to_ascii_lowercase();
    let vk = match lower.as_str() {
        "wheelup" => return Some(WheelUp),
        "wheeldown" => return Some(WheelDown),
        "space" => 0x20,
        "enter" => 0x0D,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "back" | "backspace" => 0x08,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "lshift" => 0xA0,
        "rshift" => 0xA1,
        "lctrl" => 0xA2,
        "rctrl" => 0xA3,
        "lalt" => 0xA4,
        "ralt" => 0xA5,
        "capslock" => 0x14,
        "mouse1" | "mouseleft" => 0x01,
        "mouse2" | "mouseright" => 0x02,
        "mouse3" | "mousemiddle" => 0x04,
        "mouse4" => 0x05,
        "mouse5" => 0x06,
        hex if hex.starts_with("0x") => {
            u8::from_str_radix(&hex[2..], 16).ok().filter(|&v| v != 0)?
        }
        f if f.len() >= 2 && f.starts_with('f') => match f[1..].parse::<u8>() {
            Ok(n @ 2..=12) => 0x6F + n,
            _ => return None,
        },
        c if c.len() == 1 && c.as_bytes()[0].is_ascii_alphanumeric() => {
            c.as_bytes()[0].to_ascii_uppercase()
        }
        _ => return None,
    };
    Some(Key(vk))
}

/// A target by name (lower case): `a`, `b`, `x`, `y`, `lb`, `rb`, `lt`,
/// `rt`, `ls` and `rs` (the stick clicks, or `l3` and `r3`), `up`, `down`,
/// `left`, `right` (the D-pad), `menu`, `view`, `lup`, `ldown`, `lleft`,
/// `lright` and `rup`, `rdown`, `rleft`, `rright` (the sticks), `walk`.
pub(super) fn target(name: &str) -> Option<Action> {
    Some(match name {
        "a" => Button(A),
        "b" => Button(B),
        "x" => Button(X),
        "y" => Button(Y),
        "lb" => Button(LEFT_SHOULDER),
        "rb" => Button(RIGHT_SHOULDER),
        "lt" => LeftTrigger,
        "rt" => RightTrigger,
        "ls" | "l3" => Button(LEFT_STICK),
        "rs" | "r3" => Button(RIGHT_STICK),
        "up" => Button(UP),
        "down" => Button(DOWN),
        "left" => Button(LEFT),
        "right" => Button(RIGHT),
        "menu" | "start" => Button(MENU),
        "view" | "select" => Button(VIEW),
        "lup" => LeftStick(Up),
        "ldown" => LeftStick(Down),
        "lleft" => LeftStick(Left),
        "lright" => LeftStick(Right),
        "rup" => RightStick(Up),
        "rdown" => RightStick(Down),
        "rleft" => RightStick(Left),
        "rright" => RightStick(Right),
        "walk" => Walk,
        _ => return None,
    })
}

/// The mouse since the last poll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Mouse {
    /// Movement in pixels, right and down positive.
    pub dx: i32,
    pub dy: i32,
    /// Wheel notches, away from the user positive.
    pub wheel: i32,
    /// Mouse buttons held, by virtual key (bit `vk`).
    pub buttons: u8,
}

impl Mouse {
    pub(super) fn holds(&self, vk: u8) -> bool {
        vk < 8 && self.buttons & (1 << vk) != 0
    }
}

/// How mouse movement pushes the right stick (see the module's comment).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub enabled: bool,
    /// Pixels a second that push the stick all the way.
    pub full_speed: f32,
    pub dead_zone: f32,
    pub curve: f32,
    /// Seconds the speed is averaged over.
    pub smooth: f32,
    pub invert: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            enabled: true,
            full_speed: 1500.0,
            dead_zone: 0.2,
            curve: 0.5,
            smooth: 0.040,
            invert: false,
        }
    }
}

fn number(name: &str, value: Option<String>, default: f32, range: (f32, f32)) -> f32 {
    let Some(value) = value else {
        return default;
    };
    match value.trim().parse::<f32>() {
        Ok(v) if v.is_finite() && (range.0..=range.1).contains(&v) => v,
        _ => {
            tracing::warn!(name, value, ?range, "not understood, the default is kept");
            default
        }
    }
}

impl Look {
    pub(super) fn from_env() -> Look {
        let var = |name: &str| std::env::var(name).ok();
        let default = Look::default();
        let look = Look {
            enabled: var("VICTORY_MOUSE").is_none_or(|v| v.trim() != "0"),
            full_speed: default.full_speed
                / number(
                    "VICTORY_MOUSE_SENS",
                    var("VICTORY_MOUSE_SENS"),
                    1.0,
                    (0.01, 100.0),
                ),
            dead_zone: number(
                "VICTORY_MOUSE_DEAD_ZONE",
                var("VICTORY_MOUSE_DEAD_ZONE"),
                default.dead_zone,
                (0.0, 0.9),
            ),
            curve: number(
                "VICTORY_MOUSE_CURVE",
                var("VICTORY_MOUSE_CURVE"),
                default.curve,
                (0.1, 4.0),
            ),
            smooth: number(
                "VICTORY_MOUSE_SMOOTH",
                var("VICTORY_MOUSE_SMOOTH"),
                40.0,
                (0.0, 500.0),
            ) / 1000.0,
            invert: var("VICTORY_MOUSE_INVERT").is_some_and(|v| v.trim() == "1"),
        };
        tracing::info!(?look, "mouse look");
        look
    }
}

/// The averaged mouse speed, between polls.
#[derive(Debug, Default)]
pub(super) struct Looking {
    speed: (f32, f32),
    last: Option<u64>,
}

impl Looking {
    /// The right stick for the mouse's movement since the last poll, at
    /// `now` µs.
    pub(super) fn step(&mut self, look: &Look, dx: i32, dy: i32, now: u64) -> (f32, f32) {
        let dt = self
            .last
            .map_or(0.008, |last| now.saturating_sub(last) as f32 / 1e6)
            .clamp(0.001, 0.1);
        self.last = Some(now);
        let speed = (dx as f32 / dt, dy as f32 / dt);
        let k = if look.smooth > 0.0 {
            1.0 - (-dt / look.smooth).exp()
        } else {
            1.0
        };
        self.speed.0 += (speed.0 - self.speed.0) * k;
        self.speed.1 += (speed.1 - self.speed.1) * k;
        let length = self.speed.0.hypot(self.speed.1);
        // Slower than a pixel in a second: at rest.
        if length < 1.0 {
            self.speed = (0.0, 0.0);
            return (0.0, 0.0);
        }
        let push = (length / look.full_speed).min(1.0).powf(look.curve);
        let push = look.dead_zone + (1.0 - look.dead_zone) * push;
        let x = self.speed.0 / length * push;
        // Mouse down is stick down unless inverted (the stick's up is +).
        let y = -self.speed.1 / length * push;
        (x, if look.invert { -y } else { y })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_and_changes_parse() {
        assert_eq!(Keymap::parse("").0, Keymap::pc());
        assert_eq!(Keymap::parse(" Classic ").0, Keymap::classic());
        let (map, wrong) = Keymap::parse("pc, Space=X, LShift=a, G=none, R=none, Q=nothing, 7");
        assert_eq!(wrong, ["Q=nothing", "7"]);
        assert!(map.0.contains(&(Key(0x20), Button(X))));
        assert!(!map.0.contains(&(Key(0x20), Button(A))));
        assert!(map.0.contains(&(Key(0xA0), Button(A))));
        assert!(!map.0.iter().any(|&(i, _)| i == Key(b'R')));
        // Without a layout named, the PC one is changed.
        let (map, wrong) = Keymap::parse("WheelUp=rb;Mouse4=lt;F5=menu;0xC0=view");
        assert!(wrong.is_empty());
        assert!(map.0.contains(&(WheelUp, Button(RIGHT_SHOULDER))));
        assert!(map.0.contains(&(Key(0x05), LeftTrigger)));
        assert!(map.0.contains(&(Key(0x74), Button(MENU))));
        assert!(map.0.contains(&(Key(0xC0), Button(VIEW))));
        assert_eq!(key("F1"), None);
        assert_eq!(key("0x00"), None);
    }

    #[test]
    fn the_pc_layout_presses_the_pad() {
        let map = Keymap::pc();
        let held = [
            Key(b'W'),
            Key(b'D'),
            Key(0x01),
            Key(0x02),
            Key(0x20),
            WheelDown,
        ];
        let pad = map.pad(|i| held.contains(&i), (0.0, 0.0));
        assert_eq!(pad.buttons, A | DOWN);
        assert_eq!((pad.left_trigger, pad.right_trigger), (1.0, 1.0));
        let rim = std::f32::consts::FRAC_1_SQRT_2;
        assert!((pad.left_x - rim).abs() < 1e-6 && (pad.left_y - rim).abs() < 1e-6);
        // Walking: half way.
        let pad = map.pad(|i| i == Key(b'S') || i == Key(0xA4), (0.3, -0.5));
        assert_eq!(
            (pad.left_x, pad.left_y, pad.right_x, pad.right_y),
            (0.0, -0.5, 0.3, -0.5)
        );
    }

    #[test]
    fn mouse_speed_pushes_the_stick() {
        let look = Look {
            smooth: 0.0,
            ..Look::default()
        };
        let mut looking = Looking::default();
        // At rest, nothing.
        assert_eq!(looking.step(&look, 0, 0, 0), (0.0, 0.0));
        // A slow move to the right: past the dead zone, but not by much.
        let (x, y) = looking.step(&look, 1, 0, 8_000);
        assert!(x > look.dead_zone && x < 0.5 && y == 0.0, "{x}");
        // Fast up: all the way up.
        let (x, y) = looking.step(&look, 0, -100, 16_000);
        assert_eq!((x, y), (0.0, 1.0));
        let inverted = Look {
            invert: true,
            ..look
        };
        assert_eq!(looking.step(&inverted, 0, -100, 24_000), (0.0, -1.0));
        // Stopping: at rest at once without smoothing.
        assert_eq!(looking.step(&look, 0, 0, 32_000), (0.0, 0.0));
    }

    #[test]
    fn smoothing_eases_in_and_out() {
        let look = Look::default();
        let mut looking = Looking::default();
        looking.step(&look, 0, 0, 0);
        let first = looking.step(&look, 20, 0, 8_000).0;
        let second = looking.step(&look, 20, 0, 16_000).0;
        assert!(first > 0.0 && second > first);
        let mut t = 16_000;
        let mut last = second;
        loop {
            t += 8_000;
            let x = looking.step(&look, 0, 0, t).0;
            assert!(x <= last);
            last = x;
            if x == 0.0 {
                break;
            }
            assert!(t < 1_000_000, "comes to rest");
        }
    }
}
