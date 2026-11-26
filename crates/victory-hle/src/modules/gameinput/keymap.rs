//! The keyboard and the mouse as one pad, laid out as a PC action game of
//! this kind lays them out: a layout on foot, one in vehicles and one in
//! aircraft (W is moving on foot, the accelerator in a car, the throttle in
//! a plane), and a general one that holds in all three. Each action presses
//! the pad button the console version uses for it; two keys can do it.
//!
//! The title cannot say whether the player is in a vehicle, so the layout
//! follows the enter/exit key (F) when [`Settings::auto_mode`] is on, and
//! F5 goes to the next one. The menu (`menu`, F2) changes keys and the
//! settings; both are kept in a file between runs ([`save`], [`load`]).
//!
//! The mouse is the right stick while it is captured: a console title only
//! turns its camera as fast as the stick is pushed, so the stick is pushed
//! as far as the mouse moves fast, past the title's dead zone and through a
//! curve that undoes the title's own ([`Look`]).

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
    /// These buttons, together.
    Button(u32),
    LeftTrigger,
    RightTrigger,
    LeftStick(Dir),
}

use Action::{Button, LeftStick, LeftTrigger, RightTrigger};
use Dir::{Down, Left, Right, Up};
use Input::{Key, WheelDown, WheelUp};

/// The mouse buttons, as virtual keys.
pub(super) const MOUSE_BUTTONS: [u8; 5] = [0x01, 0x02, 0x04, 0x05, 0x06];

/// Keys of our own, never given to an action: the menu, the layout.
pub(super) const MENU_KEY: u8 = 0x71; // F2
pub(super) const MODE_KEY: u8 = 0x74; // F5
/// The mouse's own (`host`): let go and take again.
pub(super) const CAPTURE_KEY: u8 = 0x70; // F1

/// How long a turn of the wheel holds its target down: the title reads the
/// pad once a frame (as rarely as every 100 ms), and a shorter press would
/// often fall between two frames.
pub(super) const WHEEL_HOLD_US: u64 = 150_000;

/// Which layout is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Foot,
    Vehicle,
    Air,
}

impl Mode {
    pub(super) fn next(self) -> Mode {
        match self {
            Mode::Foot => Mode::Vehicle,
            Mode::Vehicle => Mode::Air,
            Mode::Air => Mode::Foot,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Mode::Foot => "A PIEDI",
            Mode::Vehicle => "VEICOLO",
            Mode::Air => "VELIVOLO",
        }
    }

    pub(super) fn layout(self) -> Layout {
        match self {
            Mode::Foot => Layout::Foot,
            Mode::Vehicle => Layout::Vehicle,
            Mode::Air => Layout::Air,
        }
    }
}

/// A list of actions: one per mode, and the general one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    Foot,
    Vehicle,
    Air,
    General,
}

pub(super) const LAYOUTS: [Layout; 4] = [Layout::Foot, Layout::Vehicle, Layout::Air, Layout::General];

impl Layout {
    fn index(self) -> usize {
        self as usize
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Layout::Foot => "A PIEDI",
            Layout::Vehicle => "VEICOLO",
            Layout::Air => "VELIVOLO",
            Layout::General => "GENERALE",
        }
    }

    pub(super) fn actions(self) -> &'static [Def] {
        match self {
            Layout::Foot => &FOOT,
            Layout::Vehicle => &VEHICLE,
            Layout::Air => &AIR,
            Layout::General => &GENERAL,
        }
    }

    /// The name used in the settings file.
    fn key(self) -> &'static str {
        match self {
            Layout::Foot => "foot",
            Layout::Vehicle => "vehicle",
            Layout::Air => "air",
            Layout::General => "general",
        }
    }
}

/// One action of a layout: a name for the file, one for the menu, what it
/// presses and its keys by default.
pub(super) struct Def {
    pub id: &'static str,
    pub label: &'static str,
    pub out: Action,
    pub keys: [Option<Input>; 2],
}

const fn def(id: &'static str, label: &'static str, out: Action, keys: [Option<Input>; 2]) -> Def {
    Def { id, label, out, keys }
}
const fn k(vk: u8) -> Option<Input> {
    Some(Key(vk))
}
const NONE: Option<Input> = None;

/// The action that gets in or out of a vehicle: it switches the layout.
pub(super) const VEHICLE_ACTION: &str = "vehicle";
/// The action that aims on foot: the aiming sensitivity holds meanwhile.
pub(super) const AIM_ACTION: &str = "aim";

// Virtual keys used below.
const LSHIFT: u8 = 0xA0;
const LCTRL: u8 = 0xA2;
const LALT: u8 = 0xA4;
const SPACE: u8 = 0x20;
const TAB: u8 = 0x09;
const CAPS: u8 = 0x14;
const MOUSE_L: u8 = 0x01;
const MOUSE_R: u8 = 0x02;
const MOUSE_M: u8 = 0x04;
const PERIOD: u8 = 0xBE;
const COMMA: u8 = 0xBC;

#[rustfmt::skip]
const FOOT: [Def; 22] = [
    def("forward", "AVANTI", LeftStick(Up), [k(b'W'), NONE]),
    def("back", "INDIETRO", LeftStick(Down), [k(b'S'), NONE]),
    def("left", "SINISTRA", LeftStick(Left), [k(b'A'), NONE]),
    def("right", "DESTRA", LeftStick(Right), [k(b'D'), NONE]),
    def("sprint", "CORSA / SCATTO", Button(A), [k(LSHIFT), NONE]),
    def("jump", "SALTA / ARRAMPICATI", Button(X), [k(SPACE), NONE]),
    def("stealth", "FURTIVITA'", Button(LEFT_STICK), [k(LCTRL), NONE]),
    def("cover", "COPERTURA", Button(RIGHT_SHOULDER), [k(b'Q'), NONE]),
    def(VEHICLE_ACTION, "ENTRA NEL VEICOLO", Button(Y), [k(b'F'), NONE]),
    def("reload", "RICARICA / CORPO A CORPO", Button(B), [k(b'R'), NONE]),
    def("attack", "SPARA / ATTACCA", RightTrigger, [k(MOUSE_L), NONE]),
    def(AIM_ACTION, "MIRA", LeftTrigger, [k(MOUSE_R), NONE]),
    def("wheel", "RUOTA DELLE ARMI", Button(LEFT_SHOULDER), [k(TAB), NONE]),
    def("weapon_prev", "ARMA PRECEDENTE", Button(LEFT), [Some(WheelUp), NONE]),
    def("weapon_next", "ARMA SUCCESSIVA", Button(RIGHT), [Some(WheelDown), NONE]),
    def("flashlight", "TORCIA", Button(RIGHT), [k(b'E'), NONE]),
    def("camera", "CAMBIA VISUALE", Button(VIEW), [k(b'V'), NONE]),
    def("look_back", "GUARDA DIETRO", Button(RIGHT_STICK), [k(b'C'), NONE]),
    def("interaction", "MENU INTERAZIONE", Button(VIEW), [k(b'M'), NONE]),
    def("characters", "RUOTA PERSONAGGI", Button(DOWN), [k(LALT), NONE]),
    def("special", "ABILITA' SPECIALE", Button(LEFT_STICK | RIGHT_STICK), [k(CAPS), NONE]),
    def("phone", "TELEFONO", Button(UP), [k(0x26), k(MOUSE_M)]),
];

#[rustfmt::skip]
const VEHICLE: [Def; 17] = [
    def("accelerate", "ACCELERA", RightTrigger, [k(b'W'), NONE]),
    def("brake", "FRENA / RETROMARCIA", LeftTrigger, [k(b'S'), NONE]),
    def("steer_left", "STERZA A SINISTRA", LeftStick(Left), [k(b'A'), NONE]),
    def("steer_right", "STERZA A DESTRA", LeftStick(Right), [k(b'D'), NONE]),
    def("lean_forward", "INCLINA IN AVANTI", LeftStick(Up), [k(LSHIFT), NONE]),
    def("lean_back", "INCLINA INDIETRO", LeftStick(Down), [k(LCTRL), NONE]),
    def("handbrake", "FRENO A MANO", Button(RIGHT_SHOULDER), [k(SPACE), NONE]),
    def(VEHICLE_ACTION, "ESCI DAL VEICOLO", Button(Y), [k(b'F'), NONE]),
    def("drive_by", "SPARA DAL VEICOLO", Button(LEFT_SHOULDER), [k(MOUSE_L), NONE]),
    def("horn", "CLACSON", Button(LEFT_STICK), [k(b'E'), k(b'G')]),
    def("lights", "FARI", Button(RIGHT), [k(b'H'), NONE]),
    def("radio", "STAZIONE RADIO", Button(LEFT), [k(PERIOD), Some(WheelDown)]),
    def("radio_wheel", "RUOTA DELLA RADIO", Button(LEFT), [k(b'Q'), k(COMMA)]),
    def("look_back", "GUARDA DIETRO", Button(RIGHT_STICK), [k(b'C'), NONE]),
    def("cinematic", "TELECAMERA CINEMATOGRAFICA", Button(B), [k(b'R'), NONE]),
    def("camera", "CAMBIA VISUALE", Button(VIEW), [k(b'V'), NONE]),
    def("bike_sprint", "SCATTO IN BICICLETTA", Button(A), [k(CAPS), NONE]),
];

#[rustfmt::skip]
const AIR: [Def; 14] = [
    def("throttle_up", "AUMENTA MOTORE", RightTrigger, [k(b'W'), NONE]),
    def("throttle_down", "DIMINUISCI MOTORE", LeftTrigger, [k(b'S'), NONE]),
    def("yaw_left", "IMBARDATA A SINISTRA", Button(LEFT_SHOULDER), [k(b'A'), NONE]),
    def("yaw_right", "IMBARDATA A DESTRA", Button(RIGHT_SHOULDER), [k(b'D'), NONE]),
    def("roll_left", "ROLLIO A SINISTRA", LeftStick(Left), [k(0x64), NONE]),
    def("roll_right", "ROLLIO A DESTRA", LeftStick(Right), [k(0x66), NONE]),
    def("pitch_down", "MUSO IN GIU'", LeftStick(Up), [k(0x68), NONE]),
    def("pitch_up", "MUSO IN SU", LeftStick(Down), [k(0x65), NONE]),
    def("fire", "SPARA", Button(A), [k(MOUSE_L), NONE]),
    def("gear", "CARRELLO", Button(LEFT_STICK), [k(b'G'), NONE]),
    def("lights", "LUCI", Button(RIGHT), [k(b'H'), k(b'E')]),
    def(VEHICLE_ACTION, "ESCI DAL VELIVOLO", Button(Y), [k(b'F'), NONE]),
    def("camera", "CAMBIA VISUALE", Button(VIEW), [k(b'V'), NONE]),
    def("look_back", "GUARDA DIETRO", Button(RIGHT_STICK), [k(b'C'), NONE]),
];

#[rustfmt::skip]
const GENERAL: [Def; 7] = [
    def("pause", "PAUSA", Button(MENU), [k(0x1B), k(b'P')]),
    def("accept", "CONFERMA (MENU)", Button(A), [k(0x0D), NONE]),
    def("cancel", "INDIETRO (MENU)", Button(B), [k(0x08), NONE]),
    def("up", "CROCE SU", Button(UP), [k(0x26), NONE]),
    def("down", "CROCE GIU'", Button(DOWN), [k(0x28), NONE]),
    def("pad_left", "CROCE SINISTRA", Button(LEFT), [k(0x25), NONE]),
    def("pad_right", "CROCE DESTRA", Button(RIGHT), [k(0x27), NONE]),
];

/// The pad button a key presses in the stand-in pad's first layout
/// (scripted keys, `VICTORY_KEYS`).
#[cfg_attr(not(all(windows, feature = "diagnostics")), allow(dead_code))]
pub(super) fn classic_button(vk: u8) -> Option<u32> {
    const CLASSIC: [(u8, u32); 14] = [
        (0x1B, MENU),
        (0x09, VIEW),
        (0x0D, A),
        (0x08, B),
        (b'X', X),
        (b'Y', Y),
        (0x26, UP),
        (0x28, DOWN),
        (0x25, LEFT),
        (0x27, RIGHT),
        (b'Q', LEFT_SHOULDER),
        (b'E', RIGHT_SHOULDER),
        (b'F', LEFT_STICK),
        (b'H', RIGHT_STICK),
    ];
    CLASSIC.iter().find(|(key, _)| *key == vk).map(|&(_, b)| b)
}

/// The keys of every action, by layout.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Keymap([Vec<[Option<Input>; 2]>; 4]);

impl Default for Keymap {
    fn default() -> Keymap {
        Keymap(LAYOUTS.map(|l| l.actions().iter().map(|d| d.keys).collect()))
    }
}

impl Keymap {
    pub(super) fn keys(&self, layout: Layout, action: usize) -> [Option<Input>; 2] {
        self.0[layout.index()][action]
    }

    pub(super) fn set(&mut self, layout: Layout, action: usize, slot: usize, input: Option<Input>) {
        self.0[layout.index()][action][slot] = input;
    }

    /// Whether `input` does `id` in `mode`'s layout.
    pub(super) fn does(&self, mode: Mode, id: &str, input: Input) -> bool {
        let layout = mode.layout();
        layout
            .actions()
            .iter()
            .position(|d| d.id == id)
            .is_some_and(|i| self.keys(layout, i).contains(&Some(input)))
    }

    /// The pad that `held` inputs give in `mode`, the mouse's right stick
    /// (`look`) with it.
    pub(super) fn pad(&self, mode: Mode, held: impl Fn(Input) -> bool, look: (f32, f32)) -> PadState {
        let mut pad = PadState::default();
        let mut left = [0.0f32; 4];
        for layout in [mode.layout(), Layout::General] {
            for (def, keys) in layout.actions().iter().zip(&self.0[layout.index()]) {
                if !keys.iter().flatten().any(|&i| held(i)) {
                    continue;
                }
                match def.out {
                    Button(bits) => pad.buttons |= bits,
                    LeftTrigger => pad.left_trigger = 1.0,
                    RightTrigger => pad.right_trigger = 1.0,
                    LeftStick(d) => left[d as usize] = 1.0,
                }
            }
        }
        let stick = |s: [f32; 4]| {
            let (x, y) = (s[Right as usize] - s[Left as usize], s[Up as usize] - s[Down as usize]);
            // Two keys at once go to the stick's rim, not past it.
            let length = x.hypot(y).max(1.0);
            (x / length, y / length)
        };
        (pad.left_x, pad.left_y) = stick(left);
        (pad.right_x, pad.right_y) = look;
        pad
    }
}

/// The menu's settings (levels as its bars show them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Settings {
    pub invert: bool,
    /// Mouse sensitivity on foot, aiming, driving, flying: 0 to 10.
    pub sens: [u8; 4],
    /// The title's dead zone, jumped over: 0 to 10 (a twentieth each).
    pub dead_zone: u8,
    /// How the stick follows the mouse: 0 straight, 1 medium, 2 strong.
    pub response: u8,
    /// Smoothing: 0 to 10 (10 ms each).
    pub smooth: u8,
    /// The layout follows the enter/exit key.
    pub auto_mode: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            invert: false,
            sens: [5; 4],
            dead_zone: 4,
            response: 2,
            smooth: 4,
            auto_mode: true,
        }
    }
}

pub(super) const RESPONSES: [&str; 3] = ["LINEARE", "MEDIA", "FORTE"];

impl Settings {
    /// How the mouse pushes the stick in `mode`, `aiming` or not.
    pub(super) fn look(&self, mode: Mode, aiming: bool) -> Look {
        let level = match mode {
            Mode::Foot if aiming => self.sens[1],
            Mode::Foot => self.sens[0],
            Mode::Vehicle => self.sens[2],
            Mode::Air => self.sens[3],
        };
        // Level 5 is 1, each level a 32 % step: 0.25 to 4.
        let factor = 2f32.powf((f32::from(level.min(10)) - 5.0) / 2.5);
        Look {
            full_speed: 1500.0 / factor,
            dead_zone: f32::from(self.dead_zone.min(10)) * 0.05,
            curve: [1.0, 0.7, 0.5][usize::from(self.response.min(2))],
            smooth: f32::from(self.smooth.min(10)) * 0.010,
            invert: self.invert,
        }
    }
}

/// How mouse movement pushes the right stick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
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
        Settings::default().look(Mode::Foot, false)
    }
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
        let k = if look.smooth > 0.0 { 1.0 - (-dt / look.smooth).exp() } else { 1.0 };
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

/// A key's name, as the menu shows it.
pub(super) fn key_name(input: Input) -> String {
    let vk = match input {
        WheelUp => return "ROTELLA SU".into(),
        WheelDown => return "ROTELLA GIU'".into(),
        Key(vk) => vk,
    };
    let name = match vk {
        0x01 => "MOUSE SX",
        0x02 => "MOUSE DX",
        0x04 => "CLIC ROTELLA",
        0x05 => "MOUSE 4",
        0x06 => "MOUSE 5",
        0x08 => "BACKSPACE",
        0x09 => "TAB",
        0x0D => "INVIO",
        0x14 => "BLOC MAIUSC",
        0x1B => "ESC",
        0x20 => "SPAZIO",
        0x21 => "PAG SU",
        0x22 => "PAG GIU'",
        0x23 => "FINE",
        0x24 => "HOME",
        0x25 => "FRECCIA SX",
        0x26 => "FRECCIA SU",
        0x27 => "FRECCIA DX",
        0x28 => "FRECCIA GIU'",
        0x2D => "INS",
        0x2E => "CANC",
        0x6A => "TN *",
        0x6B => "TN +",
        0x6D => "TN -",
        0x6E => "TN .",
        0x6F => "TN /",
        0xA0 => "SHIFT SX",
        0xA1 => "SHIFT DX",
        0xA2 => "CTRL SX",
        0xA3 => "CTRL DX",
        0xA4 => "ALT SX",
        0xA5 => "ALT DX",
        0xBB => "+",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        b'0'..=b'9' | b'A'..=b'Z' => return (vk as char).to_string(),
        0x60..=0x69 => return format!("TN {}", vk - 0x60),
        0x70..=0x87 => return format!("F{}", vk - 0x6F),
        _ => return format!("TASTO {vk:02X}"),
    };
    name.into()
}

/// What an action presses, by the pad's names.
pub(super) fn pad_name(action: Action) -> String {
    const NAMES: [(u32, &str); 14] = [
        (A, "A"),
        (B, "B"),
        (X, "X"),
        (Y, "Y"),
        (LEFT_SHOULDER, "LB"),
        (RIGHT_SHOULDER, "RB"),
        (LEFT_STICK, "L3"),
        (RIGHT_STICK, "R3"),
        (UP, "CROCE SU"),
        (DOWN, "CROCE GIU'"),
        (LEFT, "CROCE SX"),
        (RIGHT, "CROCE DX"),
        (MENU, "MENU"),
        (VIEW, "VIEW"),
    ];
    let dir = |d: Dir| match d {
        Up => "SU",
        Down => "GIU'",
        Left => "SX",
        Right => "DX",
    };
    match action {
        Button(bits) => NAMES
            .iter()
            .filter(|(b, _)| bits & b != 0)
            .map(|(_, n)| *n)
            .collect::<Vec<_>>()
            .join("+"),
        LeftTrigger => "LT".into(),
        RightTrigger => "RT".into(),
        LeftStick(d) => format!("LS {}", dir(d)),
    }
}

fn write_input(input: Option<Input>) -> String {
    match input {
        None => "-".into(),
        Some(WheelUp) => "wheelup".into(),
        Some(WheelDown) => "wheeldown".into(),
        Some(Key(vk)) => format!("0x{vk:02X}"),
    }
}

fn read_input(text: &str) -> Option<Option<Input>> {
    Some(match text.trim() {
        "-" | "" => None,
        "wheelup" => Some(WheelUp),
        "wheeldown" => Some(WheelDown),
        hex => Some(Key(u8::from_str_radix(hex.strip_prefix("0x")?, 16).ok().filter(|&v| v != 0)?)),
    })
}

/// The settings and keys as the file keeps them.
pub(super) fn save(settings: &Settings, keymap: &Keymap) -> String {
    let s = settings;
    let mut out = format!(
        "# VIctory: tastiera e mouse. Si cambia nel gioco con F2.\n\
         invert={}\nsens_foot={}\nsens_aim={}\nsens_drive={}\nsens_fly={}\n\
         dead_zone={}\nresponse={}\nsmooth={}\nauto_mode={}\n",
        u8::from(s.invert),
        s.sens[0],
        s.sens[1],
        s.sens[2],
        s.sens[3],
        s.dead_zone,
        s.response,
        s.smooth,
        u8::from(s.auto_mode),
    );
    for layout in LAYOUTS {
        for (i, def) in layout.actions().iter().enumerate() {
            let [a, b] = keymap.keys(layout, i);
            out += &format!("{}.{}={},{}\n", layout.key(), def.id, write_input(a), write_input(b));
        }
    }
    out
}

/// What [`save`] wrote; what it does not understand keeps its default.
pub(super) fn load(text: &str) -> (Settings, Keymap) {
    let mut s = Settings::default();
    let mut keymap = Keymap::default();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let Some((name, value)) = line.split_once('=') else { continue };
        let (name, value) = (name.trim(), value.trim());
        let level = || value.parse::<u8>().ok().map(|v| v.min(10));
        let on = || value == "1";
        match name {
            "invert" => s.invert = on(),
            "auto_mode" => s.auto_mode = on(),
            "sens_foot" => s.sens[0] = level().unwrap_or(s.sens[0]),
            "sens_aim" => s.sens[1] = level().unwrap_or(s.sens[1]),
            "sens_drive" => s.sens[2] = level().unwrap_or(s.sens[2]),
            "sens_fly" => s.sens[3] = level().unwrap_or(s.sens[3]),
            "dead_zone" => s.dead_zone = level().unwrap_or(s.dead_zone),
            "response" => s.response = level().unwrap_or(s.response).min(2),
            "smooth" => s.smooth = level().unwrap_or(s.smooth),
            _ => {
                let Some((layout, id)) = name.split_once('.') else { continue };
                let Some(layout) = LAYOUTS.into_iter().find(|l| l.key() == layout) else { continue };
                let Some(i) = layout.actions().iter().position(|d| d.id == id) else { continue };
                let Some((a, b)) = value.split_once(',') else { continue };
                if let (Some(a), Some(b)) = (read_input(a), read_input(b)) {
                    keymap.set(layout, i, 0, a);
                    keymap.set(layout, i, 1, b);
                }
            }
        }
    }
    (s, keymap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_follow_the_mode() {
        let map = Keymap::default();
        let held = [Key(b'W'), Key(SPACE), Key(MOUSE_L)];
        let on_foot = map.pad(Mode::Foot, |i| held.contains(&i), (0.0, 0.0));
        assert_eq!((on_foot.left_y, on_foot.buttons, on_foot.right_trigger), (1.0, X, 1.0));
        // In a car W is the accelerator, Space the handbrake, the left button drive-by.
        let driving = map.pad(Mode::Vehicle, |i| held.contains(&i), (0.0, 0.0));
        assert_eq!((driving.left_y, driving.right_trigger), (0.0, 1.0));
        assert_eq!(driving.buttons, RIGHT_SHOULDER | LEFT_SHOULDER);
        let flying = map.pad(Mode::Air, |i| i == Key(b'A') || i == Key(0x68), (0.0, 0.0));
        assert_eq!((flying.buttons, flying.left_y), (LEFT_SHOULDER, 1.0));
        // The general layout holds in all of them; combined buttons press together.
        for mode in [Mode::Foot, Mode::Vehicle, Mode::Air] {
            assert_eq!(map.pad(mode, |i| i == Key(0x1B), (0.0, 0.0)).buttons, MENU);
        }
        assert_eq!(
            map.pad(Mode::Foot, |i| i == Key(CAPS), (0.0, 0.0)).buttons,
            LEFT_STICK | RIGHT_STICK
        );
        assert!(map.does(Mode::Vehicle, VEHICLE_ACTION, Key(b'F')));
        assert!(map.does(Mode::Foot, AIM_ACTION, Key(MOUSE_R)));
        let rim = std::f32::consts::FRAC_1_SQRT_2;
        let diagonal = map.pad(Mode::Foot, |i| i == Key(b'W') || i == Key(b'D'), (0.3, -0.5));
        assert!((diagonal.left_x - rim).abs() < 1e-6 && (diagonal.left_y - rim).abs() < 1e-6);
        assert_eq!((diagonal.right_x, diagonal.right_y), (0.3, -0.5));
    }

    #[test]
    fn ids_are_unique_and_names_fit() {
        for layout in LAYOUTS {
            let actions = layout.actions();
            for (i, a) in actions.iter().enumerate() {
                assert!(actions[i + 1..].iter().all(|b| b.id != a.id), "{}", a.id);
                assert!(a.label.len() <= 26 && a.label.is_ascii(), "{}", a.label);
                for key in a.keys.into_iter().flatten() {
                    assert!(key_name(key).len() <= 12, "{}", key_name(key));
                    if let Key(vk) = key {
                        assert!(![MENU_KEY, MODE_KEY, CAPTURE_KEY].contains(&vk));
                    }
                }
            }
        }
    }

    #[test]
    fn the_file_keeps_settings_and_keys() {
        let settings = Settings {
            invert: true,
            sens: [1, 2, 3, 10],
            response: 0,
            ..Settings::default()
        };
        let mut keymap = Keymap::default();
        keymap.set(Layout::Foot, 5, 0, Some(Key(b'J')));
        keymap.set(Layout::Vehicle, 0, 1, Some(WheelUp));
        keymap.set(Layout::General, 0, 1, None);
        let text = save(&settings, &keymap);
        assert_eq!(load(&text), (settings, keymap));
        // Unknown and broken lines are left out.
        let (s, k) = load("sens_foot=7\nfoot.nothing=0x20,-\nfoot.jump=zz,-\nbroken");
        assert_eq!(s.sens[0], 7);
        assert_eq!(k, Keymap::default());
    }

    #[test]
    fn mouse_speed_pushes_the_stick() {
        let look = Look { smooth: 0.0, ..Look::default() };
        let mut looking = Looking::default();
        assert_eq!(looking.step(&look, 0, 0, 0), (0.0, 0.0));
        let (x, y) = looking.step(&look, 1, 0, 8_000);
        assert!(x > look.dead_zone && x < 0.5 && y == 0.0, "{x}");
        let (x, y) = looking.step(&look, 0, -100, 16_000);
        assert_eq!((x, y), (0.0, 1.0));
        let inverted = Look { invert: true, ..look };
        assert_eq!(looking.step(&inverted, 0, -100, 24_000), (0.0, -1.0));
        assert_eq!(looking.step(&look, 0, 0, 32_000), (0.0, 0.0));
    }

    #[test]
    fn sensitivity_and_settings_shape_the_look() {
        let mut s = Settings::default();
        let normal = s.look(Mode::Foot, false);
        assert_eq!((normal.full_speed, normal.curve), (1500.0, 0.5));
        assert!((normal.dead_zone - 0.2).abs() < 1e-6 && (normal.smooth - 0.04).abs() < 1e-6);
        s.sens = [10, 0, 5, 5];
        assert_eq!(s.look(Mode::Foot, false).full_speed, 1500.0 / 4.0);
        assert_eq!(s.look(Mode::Foot, true).full_speed, 1500.0 * 4.0);
        assert_eq!(s.look(Mode::Vehicle, true).full_speed, 1500.0);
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
