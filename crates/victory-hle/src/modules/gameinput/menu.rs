//! The keyboard and mouse menu (F2): the mouse's settings, and a page of
//! keys per layout, as a PC action game's settings show them. Driven by the
//! keys pressed while it is open (the title sees none of them) and shown by
//! the presenter ([`victory_gpu::overlay`]).

use super::keymap::{
    self, CAPTURE_KEY, Input, Keymap, LAYOUTS, Layout, MENU_KEY, MODE_KEY, Mode, RESPONSES,
    Settings, pad_name,
};

/// What the menu works on.
pub(super) struct Controls {
    pub settings: Settings,
    pub keymap: Keymap,
    pub mode: Mode,
}

/// A page's text, and the line shown chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Screen {
    pub lines: Vec<String>,
    pub chosen: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Settings,
    Keys(Layout),
}

/// What a press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Nothing,
    /// The settings or keys changed: they are saved.
    Changed,
    Close,
}

/// Rows of a page shown at once.
const ROWS: usize = 20;
const MAIN: [&str; 6] = [
    "IMPOSTAZIONI MOUSE E CONTROLLI",
    "ASSEGNAZIONE TASTI: A PIEDI",
    "ASSEGNAZIONE TASTI: VEICOLO",
    "ASSEGNAZIONE TASTI: VELIVOLO",
    "ASSEGNAZIONE TASTI: GENERALE",
    "CHIUDI",
];
const SETTINGS: [&str; 11] = [
    "INVERTI MOUSE",
    "SENSIBILITA' MOUSE A PIEDI",
    "SENSIBILITA' MOUSE IN MIRA",
    "SENSIBILITA' MOUSE ALLA GUIDA",
    "SENSIBILITA' MOUSE IN VOLO",
    "ZONA MORTA LEVETTA",
    "RISPOSTA DEL MOUSE",
    "FLUIDITA' DEL MOUSE",
    "CAMBIO AUTOMATICO CON IL TASTO F",
    "MODALITA' ATTUALE",
    "RIPRISTINA PREDEFINITI",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Clear,
    Close,
}

fn key(input: Input) -> Option<Key> {
    use Input::{Key as K, WheelDown, WheelUp};
    Some(match input {
        K(0x26) | K(b'W') | WheelUp => Key::Up,
        K(0x28) | K(b'S') | WheelDown => Key::Down,
        K(0x25) | K(b'A') => Key::Left,
        K(0x27) | K(b'D') => Key::Right,
        K(0x0D) | K(0x20) | K(0x01) => Key::Ok,
        K(0x1B) | K(0x08) | K(0x02) => Key::Back,
        K(0x2E) => Key::Clear,
        K(MENU_KEY) => Key::Close,
        _ => return None,
    })
}

pub(super) struct Menu {
    page: Page,
    chosen: usize,
    /// The key column chosen on a page of keys.
    column: usize,
    /// The next key pressed goes to the chosen action.
    waiting: bool,
    /// The first row shown.
    top: usize,
}

impl Default for Menu {
    fn default() -> Menu {
        Menu {
            page: Page::Main,
            chosen: 0,
            column: 0,
            waiting: false,
            top: 0,
        }
    }
}

fn bar(level: u8) -> String {
    let level = usize::from(level.min(10));
    format!("< {}{} {level:>2} >", "=".repeat(level), "-".repeat(10 - level))
}

fn yes(on: bool) -> &'static str {
    if on { "< SI >" } else { "< NO >" }
}

impl Menu {
    fn rows(&self) -> usize {
        match self.page {
            Page::Main => MAIN.len(),
            Page::Settings => SETTINGS.len(),
            Page::Keys(layout) => layout.actions().len(),
        }
    }

    fn go(&mut self, page: Page) {
        *self = Menu {
            page,
            ..Menu::default()
        };
    }

    /// Back from a page, or out of the menu from the first.
    fn back(&mut self) -> Effect {
        match self.page {
            Page::Main => Effect::Close,
            page => {
                let from = match page {
                    Page::Settings => 0,
                    Page::Keys(layout) => 1 + LAYOUTS.iter().position(|&l| l == layout).unwrap_or(0),
                    Page::Main => 0,
                };
                self.go(Page::Main);
                self.chosen = from;
                Effect::Nothing
            }
        }
    }

    /// One input pressed while the menu is open.
    pub(super) fn press(&mut self, input: Input, c: &mut Controls) -> Effect {
        if self.waiting {
            if let Input::Key(vk) = input
                && [MENU_KEY, MODE_KEY, CAPTURE_KEY].contains(&vk)
            {
                return Effect::Nothing;
            }
            self.waiting = false;
            if input == Input::Key(0x1B) {
                return Effect::Nothing;
            }
            let Page::Keys(layout) = self.page else {
                return Effect::Nothing;
            };
            c.keymap.set(layout, self.chosen, self.column, Some(input));
            return Effect::Changed;
        }
        let Some(key) = key(input) else {
            return Effect::Nothing;
        };
        let rows = self.rows();
        match key {
            Key::Close => return Effect::Close,
            Key::Back => return self.back(),
            Key::Up => self.chosen = (self.chosen + rows - 1) % rows,
            Key::Down => self.chosen = (self.chosen + 1) % rows,
            _ => return self.act(key, c),
        }
        if self.chosen < self.top {
            self.top = self.chosen;
        } else if self.chosen >= self.top + ROWS {
            self.top = self.chosen + 1 - ROWS;
        }
        Effect::Nothing
    }

    /// Ok, left, right and clear on the chosen row.
    fn act(&mut self, key: Key, c: &mut Controls) -> Effect {
        let step = |level: &mut u8, max: u8| match key {
            Key::Left => *level = level.saturating_sub(1),
            Key::Right | Key::Ok => *level = (*level + 1).min(max),
            _ => {}
        };
        match self.page {
            Page::Main if key == Key::Ok => match self.chosen {
                0 => self.go(Page::Settings),
                5 => return Effect::Close,
                i => self.go(Page::Keys(LAYOUTS[i - 1])),
            },
            Page::Main => {}
            Page::Settings => {
                let s = &mut c.settings;
                match self.chosen {
                    0 if key != Key::Clear => s.invert = !s.invert,
                    i @ 1..=4 => step(&mut s.sens[i - 1], 10),
                    5 => step(&mut s.dead_zone, 10),
                    6 => match key {
                        Key::Left => s.response = (s.response + 2) % 3,
                        Key::Right | Key::Ok => s.response = (s.response + 1) % 3,
                        _ => {}
                    },
                    7 => step(&mut s.smooth, 10),
                    8 if key != Key::Clear => s.auto_mode = !s.auto_mode,
                    9 => {
                        c.mode = match key {
                            Key::Left => c.mode.next().next(),
                            Key::Right | Key::Ok => c.mode.next(),
                            _ => c.mode,
                        };
                        return Effect::Nothing;
                    }
                    10 if key == Key::Ok => {
                        c.settings = Settings::default();
                        c.keymap = Keymap::default();
                    }
                    _ => return Effect::Nothing,
                }
                return Effect::Changed;
            }
            Page::Keys(layout) => match key {
                Key::Left | Key::Right => self.column ^= 1,
                Key::Ok => self.waiting = true,
                Key::Clear => {
                    c.keymap.set(layout, self.chosen, self.column, None);
                    return Effect::Changed;
                }
                _ => {}
            },
        }
        Effect::Nothing
    }

    /// The page as it is now.
    pub(super) fn screen(&self, c: &Controls) -> Screen {
        let title = match self.page {
            Page::Main => "TASTIERA E MOUSE".to_string(),
            Page::Settings => "TASTIERA E MOUSE - IMPOSTAZIONI".to_string(),
            Page::Keys(layout) => format!("ASSEGNAZIONE TASTI - {}", layout.name()),
        };
        let mut lines = vec![
            title,
            format!("MODALITA' ATTUALE: {}  (F5 PER CAMBIARE)", c.mode.name()),
            String::new(),
        ];
        if let Page::Keys(_) = self.page {
            lines.push(format!("{:<27}{:<14}{:<14}{}", "AZIONE", " TASTO 1", " TASTO 2", "PAD"));
        }
        let first = lines.len();
        let rows: Vec<String> = match self.page {
            Page::Main => MAIN.iter().map(|s| s.to_string()).collect(),
            Page::Settings => {
                let s = &c.settings;
                SETTINGS
                    .iter()
                    .enumerate()
                    .map(|(i, label)| {
                        let value = match i {
                            0 => yes(s.invert).to_string(),
                            1..=4 => bar(s.sens[i - 1]),
                            5 => bar(s.dead_zone),
                            6 => format!("< {} >", RESPONSES[usize::from(s.response.min(2))]),
                            7 => bar(s.smooth),
                            8 => yes(s.auto_mode).to_string(),
                            9 => format!("< {} >", c.mode.name()),
                            _ => String::new(),
                        };
                        format!("{label:<36}{value}")
                    })
                    .collect()
            }
            Page::Keys(layout) => layout
                .actions()
                .iter()
                .enumerate()
                .map(|(i, def)| {
                    let keys = c.keymap.keys(layout, i);
                    let cell = |slot: usize| {
                        let here = i == self.chosen && slot == self.column;
                        let name = if here && self.waiting {
                            "PREMI TASTO".to_string()
                        } else {
                            keys[slot].map_or("-".to_string(), keymap::key_name)
                        };
                        if here { format!("[{name}]") } else { format!(" {name}") }
                    };
                    format!("{:<27}{:<14}{:<14}{}", def.label, cell(0), cell(1), pad_name(def.out))
                })
                .collect(),
        };
        let shown = rows.len().min(ROWS);
        lines.extend(rows.into_iter().skip(self.top).take(shown));
        lines.push(String::new());
        lines.push(
            match self.page {
                Page::Main => "SU/GIU': SCEGLI   INVIO: APRI   ESC O F2: CHIUDI",
                Page::Settings => "SU/GIU': SCEGLI   SX/DX: CAMBIA   ESC: INDIETRO",
                Page::Keys(_) if self.waiting => "PREMI IL NUOVO TASTO   ESC: ANNULLA",
                Page::Keys(_) => "INVIO: CAMBIA   CANC: TOGLI   SX/DX: COLONNA   ESC: INDIETRO",
            }
            .to_string(),
        );
        if let Page::Keys(_) = self.page {
            lines.push("IL GIOCO MOSTRA I TASTI DEL PAD: LA COLONNA PAD DICE QUALE".to_string());
        }
        Screen {
            lines,
            chosen: Some(first + self.chosen - self.top),
        }
    }
}

/// The note shown when the layout changes.
pub(super) fn mode_note(mode: Mode) -> String {
    format!("COMANDI: {}   (F5 PER CAMBIARE, F2 MENU)", mode.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Input::Key as K;

    fn controls() -> Controls {
        Controls {
            settings: Settings::default(),
            keymap: Keymap::default(),
            mode: Mode::Foot,
        }
    }

    fn press(menu: &mut Menu, c: &mut Controls, keys: &[Input]) -> Vec<Effect> {
        keys.iter().map(|&k| menu.press(k, c)).collect()
    }

    #[test]
    fn a_key_is_given_to_an_action() {
        let (mut menu, mut c) = (Menu::default(), controls());
        // Down to the keys on foot, the sixth action (jump), the second key.
        press(&mut menu, &mut c, &[K(0x28), K(0x0D)]);
        press(&mut menu, &mut c, &[K(0x28); 5]);
        press(&mut menu, &mut c, &[K(0x27), K(0x0D)]);
        let screen = menu.screen(&c);
        let row = &screen.lines[screen.chosen.unwrap()];
        assert!(row.starts_with("SALTA") && row.contains("[PREMI TASTO]") && row.ends_with('X'), "{row}");
        // F2 does not count; J does.
        assert_eq!(menu.press(K(MENU_KEY), &mut c), Effect::Nothing);
        assert_eq!(menu.press(K(b'J'), &mut c), Effect::Changed);
        assert_eq!(c.keymap.keys(Layout::Foot, 5), [Some(K(0x20)), Some(K(b'J'))]);
        // Delete takes it away again; Esc goes back, and out.
        assert_eq!(menu.press(K(0x2E), &mut c), Effect::Changed);
        assert_eq!(c.keymap.keys(Layout::Foot, 5), [Some(K(0x20)), None]);
        assert_eq!(press(&mut menu, &mut c, &[K(0x1B), K(0x1B)]), [Effect::Nothing, Effect::Close]);
    }

    #[test]
    fn settings_change_in_steps_and_go_back_to_the_defaults() {
        let (mut menu, mut c) = (Menu::default(), controls());
        press(&mut menu, &mut c, &[K(0x0D), K(0x28)]);
        assert_eq!(press(&mut menu, &mut c, &[K(0x27); 9])[0], Effect::Changed);
        assert_eq!(c.settings.sens[0], 10);
        press(&mut menu, &mut c, &[K(0x26), K(0x0D)]);
        assert!(c.settings.invert);
        let screen = menu.screen(&c);
        assert!(screen.lines.iter().any(|l| l.contains("< SI >")));
        assert!(screen.lines.iter().any(|l| l.contains("< ========== 10 >")));
        // Up from the top is the last row: back to the defaults.
        press(&mut menu, &mut c, &[K(0x26), K(0x0D)]);
        assert_eq!(c.settings, Settings::default());
    }

    #[test]
    fn pages_fit_the_box_and_long_pages_scroll() {
        let (mut menu, mut c) = (Menu::default(), controls());
        press(&mut menu, &mut c, &[K(0x28), K(0x0D)]);
        for _ in 0..Layout::Foot.actions().len() + 2 {
            let screen = menu.screen(&c);
            assert!(screen.lines.len() <= victory_gpu::overlay::LINES);
            for line in &screen.lines {
                assert!(line.len() <= victory_gpu::overlay::COLUMNS && line.is_ascii(), "{line}");
            }
            assert!(screen.chosen.unwrap() < screen.lines.len() - 2);
            menu.press(K(0x28), &mut c);
        }
        for layout in LAYOUTS {
            let mut menu = Menu::default();
            menu.go(Page::Keys(layout));
            let screen = menu.screen(&c);
            assert!(screen.lines.iter().all(|l| l.len() <= victory_gpu::overlay::COLUMNS));
        }
    }
}
