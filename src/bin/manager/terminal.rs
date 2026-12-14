//! Console input is separate from JSON I/O. Restore the previous screen and
//! console modes whenever a menu exits, including cancellation and errors.
use std::io::{self, Write};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Up,
    Down,
    Enter,
    Back,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Char(char),
    Resize,
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{cell::RefCell, thread, time::Duration};
    use windows_sys::Win32::{
        Foundation::HANDLE as Handle, System::Console::*, UI::Input::KeyboardAndMouse::*,
    };
    pub struct Mode {
        input: Handle,
        output: Handle,
        old_in: u32,
        old_out: u32,
    }
    impl Mode {
        pub fn start() -> Result<Self, String> {
            // ENABLE_VIRTUAL_TERMINAL_PROCESSING on output, pass Ctrl-C to the
            // menu on input. No persistent changes to the user's terminal.
            unsafe {
                let input = GetStdHandle(STD_INPUT_HANDLE);
                let output = GetStdHandle(STD_OUTPUT_HANDLE);
                let (mut old_in, mut old_out) = (0, 0);
                if GetConsoleMode(input, &mut old_in) == 0
                    || GetConsoleMode(output, &mut old_out) == 0
                    || SetConsoleMode(output, old_out | ENABLE_VIRTUAL_TERMINAL_PROCESSING) == 0
                {
                    return Err(
                        "Open PlayModeKit in Windows Terminal or use playmodekit.exe --help."
                            .to_owned(),
                    );
                }
                let mode = Self {
                    input,
                    output,
                    old_in,
                    old_out,
                };
                if SetConsoleMode(input, old_in & !ENABLE_PROCESSED_INPUT) == 0 {
                    return Err("Unable to configure keyboard input.".into());
                }
                let _ = io::stdout().write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H");
                let _ = io::stdout().flush();
                Ok(mode)
            }
        }
    }
    impl Drop for Mode {
        fn drop(&mut self) {
            let _ = io::stdout().write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l");
            let _ = io::stdout().flush();
            unsafe {
                SetConsoleMode(self.input, self.old_in);
                SetConsoleMode(self.output, self.old_out);
            }
        }
    }
    pub fn size() -> (usize, usize) {
        // The srWindow RECT is measured in character cells, inclusive.
        let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
        if unsafe { GetConsoleScreenBufferInfo(GetStdHandle(STD_OUTPUT_HANDLE), &mut info) } != 0 {
            let w = i32::from(info.srWindow.Right) - i32::from(info.srWindow.Left) + 1;
            let h = i32::from(info.srWindow.Bottom) - i32::from(info.srWindow.Top) + 1;
            if w > 0 && h > 0 {
                return (w as usize, h as usize);
            }
        }
        (80, 25)
    }
    // Read and poll the same Unicode event stream. Mixing ANSI polling with
    // wide reads could leave the first Enter after Korean text in the queue.
    #[derive(Default)]
    struct Input {
        queued: Option<(Key, u16)>,
        lead: Option<u16>,
    }
    impl Input {
        fn decode(&mut self, code: u16, ch: u16) -> Option<Key> {
            let lead = self.lead.take();
            Some(match ch {
                3 | 27 => Key::Back,
                13 => Key::Enter,
                8 => Key::Delete,
                0xd800..=0xdbff => {
                    self.lead = Some(ch);
                    return None;
                }
                0xdc00..=0xdfff => Key::Char(char::decode_utf16([lead?, ch]).next()?.ok()?),
                32..=0xffff => Key::Char(char::from_u32(ch as u32)?),
                _ => match code {
                    VK_UP => Key::Up,
                    VK_DOWN => Key::Down,
                    VK_LEFT => Key::Left,
                    VK_RIGHT => Key::Right,
                    VK_HOME => Key::Home,
                    VK_END => Key::End,
                    VK_PRIOR => Key::PageUp,
                    VK_NEXT => Key::PageDown,
                    VK_DELETE | VK_BACK => Key::Delete,
                    VK_RETURN => Key::Enter,
                    VK_ESCAPE => Key::Back,
                    _ => {
                        self.lead = lead;
                        return None;
                    }
                },
            })
        }
        fn poll(&mut self) -> bool {
            if self.queued.is_some() {
                return true;
            }
            let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
            loop {
                let mut n = 0;
                let mut event = INPUT_RECORD::default();
                // This thread is the only reader while the menu owns input.
                if unsafe { GetNumberOfConsoleInputEvents(input, &mut n) } == 0 {
                    self.queued = Some((Key::Back, 1));
                    return true;
                }
                if n == 0 {
                    return false;
                }
                if unsafe { ReadConsoleInputW(input, &mut event, 1, &mut n) } == 0 || n == 0 {
                    return false;
                }
                if u32::from(event.EventType) != KEY_EVENT {
                    continue;
                }
                // EventType identifies the active union member. The W API
                // always provides UnicodeChar, including surrogate pairs.
                let key = unsafe { event.Event.KeyEvent };
                if key.bKeyDown == 0 {
                    continue;
                }
                if let Some(k) = self.decode(key.wVirtualKeyCode, unsafe { key.uChar.UnicodeChar })
                {
                    self.queued = Some((k, key.wRepeatCount.max(1)));
                    return true;
                }
            }
        }
        fn read(&mut self) -> Option<Key> {
            if !self.poll() {
                return None;
            }
            let (k, count) = self.queued.take()?;
            if count > 1 {
                self.queued = Some((k, count - 1));
            }
            Some(k)
        }
    }
    thread_local! {
        static INPUT: RefCell<Input> = RefCell::default();
    }
    pub fn pending() -> bool {
        INPUT.with_borrow_mut(Input::poll)
    }
    pub fn key() -> Key {
        let original = size();
        loop {
            if let Some(k) = INPUT.with_borrow_mut(Input::read) {
                return k;
            }
            thread::sleep(Duration::from_millis(24));
            if size() != original {
                return Key::Resize;
            }
        }
    }
    #[test]
    fn unicode_input_preserves_navigation() {
        let mut input = Input::default();
        assert_eq!(input.decode(0, '부' as u16), Some(Key::Char('부')));
        assert_eq!(input.decode(VK_RETURN, 13), Some(Key::Enter));
        assert_eq!(input.decode(0, 0xd83c), None);
        assert_eq!(input.decode(0, 0xdf0d), Some(Key::Char('🌍')));
        assert_eq!(input.decode(VK_DOWN, 0), Some(Key::Down));
        assert_eq!(input.decode(0, 'à' as u16), Some(Key::Char('à')));
    }
}
#[cfg(not(windows))]
mod platform {
    use super::*;
    pub struct Mode;
    impl Mode {
        pub fn start() -> Result<Self, String> {
            Err("This release requires Windows.".into())
        }
    }
    pub fn size() -> (usize, usize) {
        (80, 25)
    }
    pub fn key() -> Key {
        Key::Back
    }
    pub fn pending() -> bool {
        false
    }
}
pub use platform::*;
