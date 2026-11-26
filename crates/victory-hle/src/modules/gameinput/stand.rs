//! The stand-in pad the keyboard and the mouse make, poll by poll: the
//! layout in use, the menu while it is open (the title then sees nothing of
//! them), the notes over the picture, and the settings file.

use std::path::PathBuf;

use super::PadState;
use super::keymap::{
    self, AIM_ACTION, Input, Looking, MENU_KEY, MODE_KEY, Mode, Mouse, VEHICLE_ACTION,
};
use super::menu::{Controls, Effect, Menu, Screen, mode_note};

/// How long a note stays, µs.
const NOTE_US: u64 = 3_000_000;
const HINT_US: u64 = 6_000_000;

pub(super) struct Stand {
    pub controls: Controls,
    mouse: bool,
    /// Where the settings are kept, if anywhere.
    file: Option<PathBuf>,
    menu: Option<Menu>,
    /// Inputs held at the last poll.
    held: Vec<Input>,
    /// Inputs held when the menu closed: they press nothing until let go.
    suppressed: Vec<Input>,
    looking: Looking,
    /// Until when (µs) the last wheel turn up and down holds its target.
    wheel_until: [u64; 2],
    note: Option<(String, u64)>,
    captured: bool,
    hinted: bool,
}

/// What a poll gives.
pub(super) struct Step {
    pub pad: PadState,
    /// The menu is open: the title's keyboard sees no keys either.
    pub quiet: bool,
}

impl Stand {
    pub(super) fn new(controls: Controls, mouse: bool, file: Option<PathBuf>) -> Stand {
        Stand {
            controls,
            mouse,
            file,
            menu: None,
            held: Vec::new(),
            suppressed: Vec::new(),
            looking: Looking::default(),
            wheel_until: [0; 2],
            note: None,
            captured: false,
            hinted: false,
        }
    }

    /// The settings file's, or the defaults.
    pub(super) fn load(mouse: bool, file: Option<PathBuf>) -> Stand {
        let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let (settings, keymap) = keymap::load(text.as_deref().unwrap_or(""));
        tracing::info!(file = ?file, found = text.is_some(), "keyboard and mouse settings");
        let controls = Controls {
            settings,
            keymap,
            mode: Mode::Foot,
        };
        Stand::new(controls, mouse, file)
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let text = keymap::save(&self.controls.settings, &self.controls.keymap);
        if let Err(e) = std::fs::write(file, text) {
            tracing::warn!(file = %file.display(), error = %e, "keyboard and mouse settings not saved");
        }
    }

    fn say(&mut self, text: String, now: u64, how_long: u64) {
        self.note = Some((text, now + how_long));
    }

    /// The menu's page, if it is open.
    pub(super) fn screen(&self) -> Option<Screen> {
        self.menu.as_ref().map(|m| m.screen(&self.controls))
    }

    /// The note shown at `now`, if any.
    pub(super) fn note(&self, now: u64) -> Option<&str> {
        self.note
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(text, _)| text.as_str())
    }

    /// One poll: `keys` the virtual keys held, `mouse` the mouse since the
    /// last poll, `captured` whether it is captured.
    pub(super) fn step(&mut self, keys: &[u8], mouse: Mouse, captured: bool, now: u64) -> Step {
        let held: Vec<Input> = keys
            .iter()
            .map(|&vk| Input::Key(vk))
            .chain(
                keymap::MOUSE_BUTTONS
                    .iter()
                    .filter(|&&vk| mouse.holds(vk))
                    .map(|&vk| Input::Key(vk)),
            )
            .collect();
        let mut pressed: Vec<Input> = held.iter().filter(|i| !self.held.contains(i)).copied().collect();
        match mouse.wheel.signum() {
            1 => pressed.push(Input::WheelUp),
            -1 => pressed.push(Input::WheelDown),
            _ => {}
        }
        self.held = held;
        if captured && !self.captured && !self.hinted {
            self.hinted = true;
            self.say("F2: COMANDI E IMPOSTAZIONI   F1: LIBERA IL MOUSE".into(), now, HINT_US);
        }
        self.captured = captured;

        if self.menu.is_none() && pressed.contains(&Input::Key(MENU_KEY)) {
            self.menu = Some(Menu::default());
            pressed.retain(|&i| i != Input::Key(MENU_KEY));
            self.note = None;
        }
        if let Some(menu) = &mut self.menu {
            let mut close = false;
            let mut changed = false;
            for input in pressed {
                match menu.press(input, &mut self.controls) {
                    Effect::Nothing => {}
                    Effect::Changed => changed = true,
                    Effect::Close => {
                        close = true;
                        break;
                    }
                }
            }
            if changed {
                self.save();
            }
            if close {
                self.menu = None;
                // Esc, Enter and the rest are still down: not the title's.
                self.suppressed = self.held.clone();
                self.wheel_until = [0; 2];
                self.say(mode_note(self.controls.mode), now, NOTE_US);
            }
            self.looking = Looking::default();
            return Step {
                pad: PadState::default(),
                quiet: true,
            };
        }

        self.suppressed.retain(|i| self.held.contains(i));
        let active: Vec<Input> = self
            .held
            .iter()
            .filter(|i| !self.suppressed.contains(i))
            .copied()
            .collect();
        let c = &mut self.controls;
        let switched = if pressed.contains(&Input::Key(MODE_KEY)) {
            Some(c.mode.next())
        } else if c.settings.auto_mode
            && pressed
                .iter()
                .any(|&i| !self.suppressed.contains(&i) && c.keymap.does(c.mode, VEHICLE_ACTION, i))
        {
            Some(if c.mode == Mode::Foot { Mode::Vehicle } else { Mode::Foot })
        } else {
            None
        };
        if let Some(mode) = switched {
            c.mode = mode;
            self.say(mode_note(mode), now, NOTE_US);
        }

        let c = &self.controls;
        let hold = now + keymap::WHEEL_HOLD_US;
        if mouse.wheel > 0 {
            self.wheel_until[0] = hold;
        } else if mouse.wheel < 0 {
            self.wheel_until[1] = hold;
        }
        let wheel = self.wheel_until.map(|until| now < until);
        let aiming = c.mode == Mode::Foot
            && active.iter().any(|&i| c.keymap.does(Mode::Foot, AIM_ACTION, i));
        let look = if self.mouse {
            let look = c.settings.look(c.mode, aiming);
            self.looking.step(&look, mouse.dx, mouse.dy, now)
        } else {
            (0.0, 0.0)
        };
        let pad = c.keymap.pad(
            c.mode,
            |input| match input {
                Input::WheelUp => wheel[0],
                Input::WheelDown => wheel[1],
                key => active.contains(&key),
            },
            look,
        );
        Step { pad, quiet: false }
    }
}

#[cfg(test)]
mod tests {
    use super::super::keymap::{Keymap, Settings};
    use super::super::{A, B, MENU, RIGHT_SHOULDER, X, Y};
    use super::*;

    fn stand() -> Stand {
        let controls = Controls {
            settings: Settings::default(),
            keymap: Keymap::default(),
            mode: Mode::Foot,
        };
        Stand::new(controls, true, None)
    }

    #[test]
    fn the_enter_key_switches_to_the_vehicle_layout_and_back() {
        let mut s = stand();
        let still = Mouse::default();
        assert_eq!(s.step(b"F", still, true, 0).pad.buttons, Y);
        assert_eq!(s.controls.mode, Mode::Vehicle);
        assert!(s.note(1).unwrap().contains("VEICOLO"));
        // Held, it does not switch again; W is now the accelerator.
        let p = s.step(b"FW", still, true, 8).pad;
        assert_eq!((p.right_trigger, p.left_y), (1.0, 0.0));
        s.step(&[], still, true, 16);
        s.step(b"F", still, true, 24);
        assert_eq!(s.controls.mode, Mode::Foot);
        // F5 goes through all three.
        s.step(&[MODE_KEY], still, true, 32);
        s.step(&[], still, true, 40);
        s.step(&[MODE_KEY], still, true, 48);
        assert_eq!(s.controls.mode, Mode::Air);
        // Without the automatic change, F only presses Y.
        s.controls.settings.auto_mode = false;
        s.step(&[], still, true, 56);
        s.step(b"F", still, true, 64);
        assert_eq!(s.controls.mode, Mode::Air);
    }

    #[test]
    fn the_menu_keeps_its_keys_from_the_title() {
        let mut s = stand();
        let still = Mouse::default();
        let step = s.step(&[MENU_KEY], still, true, 0);
        assert!(step.quiet && s.screen().is_some());
        // Space opens the settings, Esc goes back: the title sees nothing.
        let step = s.step(&[MENU_KEY, 0x20], still, true, 8);
        assert_eq!((step.pad, step.quiet), (PadState::default(), true));
        assert!(s.screen().unwrap().lines[0].contains("IMPOSTAZIONI"));
        s.step(&[], still, true, 12);
        s.step(&[0x1B], still, true, 14);
        s.step(&[], still, true, 16);
        // Esc out of the main page closes; still held, Esc is not the pause.
        let step = s.step(&[0x1B], still, true, 24);
        assert!(step.quiet && s.screen().is_none());
        assert_eq!(s.step(&[0x1B], still, true, 32).pad.buttons, 0);
        assert_eq!(s.step(&[0x1B, 0x20], still, true, 40).pad.buttons, X);
        s.step(&[], still, true, 48);
        assert_eq!(s.step(&[0x1B], still, true, 56).pad.buttons, MENU);
    }

    #[test]
    fn mouse_buttons_and_the_wheel_press_their_actions() {
        let mut s = stand();
        let click = Mouse {
            buttons: 1 << 0x01 | 1 << 0x02,
            wheel: -1,
            ..Default::default()
        };
        let p = s.step(&[], click, true, 0).pad;
        assert_eq!((p.left_trigger, p.right_trigger), (1.0, 1.0));
        assert_eq!(p.buttons, super::super::RIGHT);
        // The wheel holds for a while, then lets go.
        assert_eq!(s.step(&[], Mouse::default(), true, 100_000).pad.buttons, super::super::RIGHT);
        assert_eq!(s.step(&[], Mouse::default(), true, 200_000).pad.buttons, 0);
        // In the car the left button is drive-by, Space the handbrake.
        s.controls.mode = Mode::Vehicle;
        let p = s.step(&[0x20, 0x0D, 0x08], Mouse { buttons: 1 << 0x01, ..Default::default() }, true, 300_000).pad;
        assert_eq!(p.buttons, RIGHT_SHOULDER | super::super::LEFT_SHOULDER | A | B);
    }

    #[test]
    fn the_first_capture_says_where_the_menu_is() {
        let mut s = stand();
        s.step(&[], Mouse::default(), false, 0);
        assert!(s.note(1).is_none());
        s.step(&[], Mouse::default(), true, 8);
        assert!(s.note(9).unwrap().starts_with("F2"));
        assert!(s.note(HINT_US + 9).is_none());
    }
}
