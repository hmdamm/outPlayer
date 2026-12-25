//! Keyboard shortcut mapping, `canonical_key` with XKB scan-code fallback for non-Latin layouts,
//! and action identifiers matching `_build_keymap()` in `app.py`.

use std::collections::HashMap;

use gdk4::{Key, ModifierType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModFlags(pub u8);

impl ModFlags {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 0);
    pub const CTRL: Self = Self(1 << 1);
    pub const ALT: Self = Self(1 << 2);
    pub const SUPER: Self = Self(1 << 3);

    pub fn from_gdk(state: ModifierType) -> Self {
        let mut bits = 0_u8;
        if state.contains(ModifierType::SHIFT_MASK) {
            bits |= Self::SHIFT.0;
        }
        if state.contains(ModifierType::CONTROL_MASK) {
            bits |= Self::CTRL.0;
        }
        if state.contains(ModifierType::ALT_MASK) {
            bits |= Self::ALT.0;
        }
        if state.contains(ModifierType::SUPER_MASK) || state.contains(ModifierType::META_MASK) {
            bits |= Self::SUPER.0;
        }
        Self(bits)
    }

    pub const fn with_shift(self) -> Self {
        Self(self.0 | Self::SHIFT.0)
    }

    pub const fn with_ctrl(self) -> Self {
        Self(self.0 | Self::CTRL.0)
    }

    pub const fn with_alt(self) -> Self {
        Self(self.0 | Self::ALT.0)
    }

    pub const fn has_shift(self) -> bool {
        (self.0 & Self::SHIFT.0) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyId {
    Char(char), // uppercase ASCII for letters, unshifted ASCII for punctuation/digits
    Space,
    Return,
    Enter, // Keypad Enter
    Escape,
    Tab,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    Home,
    PageUp,
    PageDown,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F10,
    F11,
    Menu,
    Kp1,
    Kp2,
    Kp4,
    Kp5,
    Kp6,
    Kp8,
    Kp9,
    MediaPlay,
    MediaPause,
    MediaTogglePlayPause,
    MediaStop,
    MediaPrev,
    MediaNext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    TogglePause,
    ToggleFullscreen,
    ExitFullscreen,
    SeekSmallBack,
    SeekSmallFwd,
    SeekMediumBack,
    SeekMediumFwd,
    SeekLargeBack,
    SeekLargeFwd,
    SeekHugeBack,
    SeekHugeFwd,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    PrevFile,
    NextFile,
    PrevChapter,
    NextChapter,
    SeekStart,
    FrameNext,
    FramePrev,
    SpeedUp,
    SpeedDown,
    SpeedReset,
    GoToDialog,
    AbSetA,
    AbSetB,
    AbClear,
    SubDelayBack,
    SubDelayFwd,
    SubDelayReset,
    AudioDelayBack,
    AudioDelayFwd,
    AudioDelayReset,
    ToggleSubVisibility,
    CycleSubTrack,
    ShowSubMenu,
    ShowAudioMenu,
    CycleAudioTrack,
    LoadSubtitleDialog,
    SubScaleUp,
    SubScaleDown,
    SubMoveUp,
    SubMoveDown,
    OpenFilesDialog,
    OpenFolderDialog,
    OpenUrlDialog,
    Stop,
    ShowPreferences,
    TogglePlaylist,
    ShowControlPanel,
    ShowAbout,
    ShowMediaInfo,
    ToggleInfo,
    ScreenshotVideo,
    ScreenshotSub,
    CopyFrameVideo,
    CopyFrameSub,
    CycleOnTop,
    WindowScale(i32),
    ZoomIn,
    ZoomOut,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    ResetGeometry,
    BrightnessDown,
    BrightnessUp,
    ContrastDown,
    ContrastUp,
    SaturationDown,
    SaturationUp,
    HueDown,
    HueUp,
    ImageReset,
    Rotate90,
    FlipH,
    FlipV,
    Quit,
    ShowMenuCenter,
}

/// Physical XKB keycode (evdev + 8) fallback for non-Latin layouts (e.g. Persian, Arabic, Russian).
pub fn scan_code_to_char(keycode: u32) -> Option<char> {
    match keycode {
        // Number row: evdev 2..=13 -> XKB 10..=21
        10 => Some('1'),
        11 => Some('2'),
        12 => Some('3'),
        13 => Some('4'),
        14 => Some('5'),
        15 => Some('6'),
        16 => Some('7'),
        17 => Some('8'),
        18 => Some('9'),
        19 => Some('0'),
        20 => Some('-'),
        21 => Some('='),
        // QWERTY row: evdev 16..=27 -> XKB 24..=35
        24 => Some('Q'),
        25 => Some('W'),
        26 => Some('E'),
        27 => Some('R'),
        28 => Some('T'),
        29 => Some('Y'),
        30 => Some('U'),
        31 => Some('I'),
        32 => Some('O'),
        33 => Some('P'),
        34 => Some('['),
        35 => Some(']'),
        // ASDF row: evdev 30..=40 -> XKB 38..=48
        38 => Some('A'),
        39 => Some('S'),
        40 => Some('D'),
        41 => Some('F'),
        42 => Some('G'),
        43 => Some('H'),
        44 => Some('J'),
        45 => Some('K'),
        46 => Some('L'),
        47 => Some(';'),
        48 => Some('\''),
        // Grave / backslash
        49 => Some('`'),
        51 => Some('\\'),
        // ZXCV row: evdev 44..=53 -> XKB 52..=61
        52 => Some('Z'),
        53 => Some('X'),
        54 => Some('C'),
        55 => Some('V'),
        56 => Some('B'),
        57 => Some('N'),
        58 => Some('M'),
        59 => Some(','),
        60 => Some('.'),
        61 => Some('/'),
        _ => None,
    }
}

fn unshift_punct(ch: char) -> char {
    match ch {
        '<' => ',',
        '>' => '.',
        '?' => '/',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '~' => '`',
        other => other.to_ascii_uppercase(),
    }
}

/// Converts a GDK key event into a canonical `(ModFlags, KeyId)` pair.
pub fn canonical_key(keyval: Key, keycode: u32, state: ModifierType) -> Option<(ModFlags, KeyId)> {
    let mods = ModFlags::from_gdk(state);
    let key_id = match keyval {
        Key::space => KeyId::Space,
        Key::Return => KeyId::Return,
        Key::KP_Enter => KeyId::Enter,
        Key::Escape => KeyId::Escape,
        Key::Tab | Key::ISO_Left_Tab => KeyId::Tab,
        Key::BackSpace => KeyId::Backspace,
        Key::Left => KeyId::Left,
        Key::Right => KeyId::Right,
        Key::Up => KeyId::Up,
        Key::Down => KeyId::Down,
        Key::Home => KeyId::Home,
        Key::Page_Up => KeyId::PageUp,
        Key::Page_Down => KeyId::PageDown,
        Key::F1 => KeyId::F1,
        Key::F2 => KeyId::F2,
        Key::F3 => KeyId::F3,
        Key::F4 => KeyId::F4,
        Key::F5 => KeyId::F5,
        Key::F6 => KeyId::F6,
        Key::F7 => KeyId::F7,
        Key::F10 => KeyId::F10,
        Key::F11 => KeyId::F11,
        Key::Menu => KeyId::Menu,
        Key::KP_1 | Key::KP_End => KeyId::Kp1,
        Key::KP_2 | Key::KP_Down => KeyId::Kp2,
        Key::KP_4 | Key::KP_Left => KeyId::Kp4,
        Key::KP_5 | Key::KP_Begin => KeyId::Kp5,
        Key::KP_6 | Key::KP_Right => KeyId::Kp6,
        Key::KP_8 | Key::KP_Up => KeyId::Kp8,
        Key::KP_9 | Key::KP_Page_Up => KeyId::Kp9,
        Key::AudioPlay => KeyId::MediaPlay,
        Key::AudioPause => KeyId::MediaPause,
        Key::AudioStop => KeyId::MediaStop,
        Key::AudioPrev => KeyId::MediaPrev,
        Key::AudioNext => KeyId::MediaNext,
        _ => {
            if let Some(ch) = keyval.to_unicode() {
                if (' '..='~').contains(&ch) {
                    let norm = if mods.has_shift() {
                        unshift_punct(ch)
                    } else {
                        ch.to_ascii_uppercase()
                    };
                    KeyId::Char(norm)
                } else {
                    // Non-Latin layout (Persian, Arabic, Russian, etc.) -> fall back to physical XKB keycode.
                    KeyId::Char(scan_code_to_char(keycode)?)
                }
            } else {
                // Dead key or keysym without Unicode mapping -> check physical keycode.
                KeyId::Char(scan_code_to_char(keycode)?)
            }
        }
    };

    // Some XKB setups report Shift+Tab as ISO_Left_Tab with or without SHIFT_MASK; normalize Tab.
    let norm_mods = if keyval == Key::ISO_Left_Tab {
        ModFlags(mods.0 & !ModFlags::SHIFT.0)
    } else {
        mods
    };
    Some((norm_mods, key_id))
}

#[derive(Debug, Clone, Copy)]
pub struct Binding {
    pub action: Action,
    pub repeat: bool,
}

pub struct KeyMap {
    map: HashMap<(ModFlags, KeyId), Binding>,
}

impl Default for KeyMap {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyMap {
    pub fn new() -> Self {
        let mut map = HashMap::new();
        let mut bind = |mods: ModFlags, key: KeyId, action: Action, repeat: bool| {
            map.insert((mods, key), Binding { action, repeat });
        };
        let n = ModFlags::NONE;
        let c = ModFlags::CTRL;
        let s = ModFlags::SHIFT;
        let a = ModFlags::ALT;
        let ca = ModFlags(ModFlags::CTRL.0 | ModFlags::ALT.0);

        // Playback / transport
        bind(n, KeyId::Space, Action::TogglePause, false);
        bind(n, KeyId::MediaPlay, Action::TogglePause, false);
        bind(n, KeyId::MediaTogglePlayPause, Action::TogglePause, false);
        bind(n, KeyId::MediaPause, Action::TogglePause, false);

        bind(n, KeyId::Return, Action::ToggleFullscreen, false);
        bind(n, KeyId::Enter, Action::ToggleFullscreen, false);
        bind(c, KeyId::Return, Action::ToggleFullscreen, false);
        bind(a, KeyId::Return, Action::ToggleFullscreen, false);
        bind(n, KeyId::F11, Action::ToggleFullscreen, false);
        bind(n, KeyId::Escape, Action::ExitFullscreen, false);

        bind(n, KeyId::Left, Action::SeekSmallBack, true);
        bind(n, KeyId::Right, Action::SeekSmallFwd, true);
        bind(c, KeyId::Left, Action::SeekMediumBack, true);
        bind(c, KeyId::Right, Action::SeekMediumFwd, true);
        bind(s, KeyId::Left, Action::SeekLargeBack, true);
        bind(s, KeyId::Right, Action::SeekLargeFwd, true);
        bind(ca, KeyId::Left, Action::SeekHugeBack, true);
        bind(ca, KeyId::Right, Action::SeekHugeFwd, true);

        bind(n, KeyId::Up, Action::VolumeUp, true);
        bind(n, KeyId::Down, Action::VolumeDown, true);
        bind(n, KeyId::Char('M'), Action::ToggleMute, false);

        bind(n, KeyId::PageUp, Action::PrevFile, false);
        bind(n, KeyId::MediaPrev, Action::PrevFile, false);
        bind(n, KeyId::PageDown, Action::NextFile, false);
        bind(n, KeyId::MediaNext, Action::NextFile, false);
        bind(s, KeyId::PageUp, Action::PrevChapter, false);
        bind(s, KeyId::PageDown, Action::NextChapter, false);

        bind(n, KeyId::Backspace, Action::SeekStart, false);
        bind(n, KeyId::Home, Action::SeekStart, false);

        bind(n, KeyId::Char('F'), Action::FrameNext, true);
        bind(n, KeyId::Char('D'), Action::FramePrev, true);
        bind(n, KeyId::Char('C'), Action::SpeedUp, true);
        bind(n, KeyId::Char('X'), Action::SpeedDown, true);
        bind(n, KeyId::Char('Z'), Action::SpeedReset, false);
        bind(n, KeyId::Char('G'), Action::GoToDialog, false);

        bind(n, KeyId::Char('['), Action::AbSetA, false);
        bind(n, KeyId::Char(']'), Action::AbSetB, false);
        bind(n, KeyId::Char('\\'), Action::AbClear, false);

        // Subtitles & audio sync
        bind(n, KeyId::Char(','), Action::SubDelayBack, true);
        bind(n, KeyId::Char('.'), Action::SubDelayFwd, true);
        bind(n, KeyId::Char('/'), Action::SubDelayReset, false);
        bind(s, KeyId::Char(','), Action::AudioDelayBack, true);
        bind(s, KeyId::Char('.'), Action::AudioDelayFwd, true);
        bind(s, KeyId::Char('/'), Action::AudioDelayReset, false);

        bind(a, KeyId::Char('H'), Action::ToggleSubVisibility, false);
        bind(a, KeyId::Char('L'), Action::CycleSubTrack, false);
        bind(n, KeyId::Char('L'), Action::ShowSubMenu, false);
        bind(n, KeyId::Char('A'), Action::ShowAudioMenu, false);
        bind(s, KeyId::Char('A'), Action::CycleAudioTrack, false);
        bind(a, KeyId::Char('A'), Action::CycleAudioTrack, false);
        bind(a, KeyId::Char('O'), Action::LoadSubtitleDialog, false);
        bind(a, KeyId::PageUp, Action::SubScaleUp, true);
        bind(a, KeyId::PageDown, Action::SubScaleDown, true);
        bind(a, KeyId::Up, Action::SubMoveUp, true);
        bind(a, KeyId::Down, Action::SubMoveDown, true);

        // Files & dialogs
        bind(c, KeyId::Char('O'), Action::OpenFilesDialog, false);
        bind(n, KeyId::F3, Action::OpenFilesDialog, false);
        bind(n, KeyId::F2, Action::OpenFolderDialog, false);
        bind(c, KeyId::Char('U'), Action::OpenUrlDialog, false);
        bind(n, KeyId::F4, Action::Stop, false);
        bind(n, KeyId::MediaStop, Action::Stop, false);
        bind(n, KeyId::F5, Action::ShowPreferences, false);
        bind(n, KeyId::F6, Action::TogglePlaylist, false);
        bind(n, KeyId::F7, Action::ShowControlPanel, false);
        bind(n, KeyId::F1, Action::ShowAbout, false);
        bind(c, KeyId::F1, Action::ShowMediaInfo, false);
        bind(n, KeyId::Tab, Action::ToggleInfo, false);

        // Screenshots & window
        bind(c, KeyId::Char('E'), Action::ScreenshotVideo, false);
        bind(ca, KeyId::Char('E'), Action::ScreenshotSub, false);
        bind(c, KeyId::Char('C'), Action::CopyFrameVideo, false);
        bind(ca, KeyId::Char('C'), Action::CopyFrameSub, false);
        bind(c, KeyId::Char('T'), Action::CycleOnTop, false);

        bind(n, KeyId::Char('1'), Action::WindowScale(50), false);
        bind(n, KeyId::Char('2'), Action::WindowScale(100), false);
        bind(n, KeyId::Char('3'), Action::WindowScale(150), false);
        bind(n, KeyId::Char('4'), Action::WindowScale(200), false);

        // Pan & Scan (numpad)
        bind(n, KeyId::Kp9, Action::ZoomIn, true);
        bind(n, KeyId::Kp1, Action::ZoomOut, true);
        bind(n, KeyId::Kp4, Action::PanLeft, true);
        bind(n, KeyId::Kp6, Action::PanRight, true);
        bind(n, KeyId::Kp8, Action::PanUp, true);
        bind(n, KeyId::Kp2, Action::PanDown, true);
        bind(n, KeyId::Kp5, Action::ResetGeometry, false);

        // Image adjustments
        bind(n, KeyId::Char('W'), Action::BrightnessDown, true);
        bind(n, KeyId::Char('E'), Action::BrightnessUp, true);
        bind(n, KeyId::Char('R'), Action::ContrastDown, true);
        bind(n, KeyId::Char('T'), Action::ContrastUp, true);
        bind(n, KeyId::Char('Y'), Action::SaturationDown, true);
        bind(n, KeyId::Char('U'), Action::SaturationUp, true);
        bind(n, KeyId::Char('I'), Action::HueDown, true);
        bind(n, KeyId::Char('O'), Action::HueUp, true);
        bind(n, KeyId::Char('Q'), Action::ImageReset, false);

        bind(a, KeyId::Char('K'), Action::Rotate90, false);
        bind(c, KeyId::Char('Z'), Action::FlipH, false);
        bind(c, KeyId::Char('V'), Action::FlipV, false);

        bind(c, KeyId::Char('Q'), Action::Quit, false);
        bind(a, KeyId::F4, Action::Quit, false);
        bind(n, KeyId::Menu, Action::ShowMenuCenter, false);
        bind(s, KeyId::F10, Action::ShowMenuCenter, false);

        Self { map }
    }

    pub fn lookup(&self, keyval: Key, keycode: u32, state: ModifierType) -> Option<Binding> {
        let (mods, key_id) = canonical_key(keyval, keycode, state)?;
        self.map.get(&(mods, key_id)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latin_and_shifted_punctuation() {
        let km = KeyMap::new();
        assert_eq!(
            km.lookup(Key::space, 65, ModifierType::empty())
                .map(|b| b.action),
            Some(Action::TogglePause)
        );
        assert_eq!(
            km.lookup(Key::period, 60, ModifierType::empty())
                .map(|b| b.action),
            Some(Action::SubDelayFwd)
        );
        assert_eq!(
            km.lookup(Key::greater, 60, ModifierType::SHIFT_MASK)
                .map(|b| b.action),
            Some(Action::AudioDelayFwd)
        );
        assert_eq!(
            km.lookup(Key::question, 61, ModifierType::SHIFT_MASK)
                .map(|b| b.action),
            Some(Action::AudioDelayReset)
        );
        assert_eq!(
            km.lookup(Key::Tab, 23, ModifierType::empty())
                .map(|b| b.action),
            Some(Action::ToggleInfo)
        );
    }

    #[test]
    fn test_non_latin_persian_and_russian_keycodes() {
        let km = KeyMap::new();
        // Persian 'ش' sits on physical A key (evdev 30 -> XKB 38).
        assert_eq!(
            km.lookup(Key::Arabic_sheen, 38, ModifierType::empty())
                .map(|b| b.action),
            Some(Action::ShowAudioMenu)
        );
        // Persian 'ل' sits on physical L key (evdev 38 -> XKB 46).
        assert_eq!(
            km.lookup(Key::Arabic_meem, 46, ModifierType::empty())
                .map(|b| b.action),
            Some(Action::ShowSubMenu)
        );
        // Russian 'Ь' sits on physical M key (evdev 50 -> XKB 58).
        assert_eq!(
            km.lookup(Key::Cyrillic_softsign, 58, ModifierType::empty())
                .map(|b| b.action),
            Some(Action::ToggleMute)
        );
        // Ctrl+O on Russian layout ('Щ' on XKB 32).
        assert_eq!(
            km.lookup(Key::Cyrillic_shcha, 32, ModifierType::CONTROL_MASK)
                .map(|b| b.action),
            Some(Action::OpenFilesDialog)
        );
    }

    #[test]
    fn test_numpad_and_repeat_flags() {
        let km = KeyMap::new();
        let zoom_in = km.lookup(Key::KP_9, 81, ModifierType::empty()).unwrap();
        assert_eq!(zoom_in.action, Action::ZoomIn);
        assert!(zoom_in.repeat);
        let reset = km.lookup(Key::KP_5, 84, ModifierType::empty()).unwrap();
        assert_eq!(reset.action, Action::ResetGeometry);
        assert!(!reset.repeat);
    }
}
