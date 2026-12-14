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
    use std::ffi::c_void;
    use std::{thread, time::Duration};
    type Handle = *mut c_void;
    #[link(name = "msvcrt")]
    unsafe extern "C" {
        fn _getwch() -> u16;
        fn _kbhit() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(id: u32) -> Handle;
        fn GetConsoleMode(h: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: Handle, mode: u32) -> i32;
        fn GetConsoleScreenBufferInfo(h: Handle, info: *mut [i16; 11]) -> i32;
    }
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
                let input = GetStdHandle(-10i32 as u32);
                let output = GetStdHandle(-11i32 as u32);
                let (mut old_in, mut old_out) = (0, 0);
                if GetConsoleMode(input, &mut old_in) == 0
                    || GetConsoleMode(output, &mut old_out) == 0
                    || SetConsoleMode(output, old_out | 4) == 0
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
                SetConsoleMode(input, old_in & !1);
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
        let mut info = [0i16; 11];
        if unsafe { GetConsoleScreenBufferInfo(GetStdHandle(-11i32 as u32), &mut info) } != 0 {
            let w = i32::from(info[7]) - i32::from(info[5]) + 1;
            let h = i32::from(info[8]) - i32::from(info[6]) + 1;
            if w > 0 && h > 0 {
                return (w as usize, h as usize);
            }
        }
        (80, 25)
    }
    pub fn pending() -> bool {
        unsafe { _kbhit() != 0 }
    }
    pub fn key() -> Key {
        let original = size();
        loop {
            if !pending() {
                thread::sleep(Duration::from_millis(24));
                if size() != original {
                    return Key::Resize;
                }
                continue;
            }
            // The CRT reports an extended key as a prefix and a scan code.
            let c = unsafe { _getwch() };
            return match c {
                0 | 224 => match unsafe { _getwch() } {
                    72 => Key::Up,
                    80 => Key::Down,
                    75 => Key::Left,
                    77 => Key::Right,
                    71 => Key::Home,
                    79 => Key::End,
                    73 => Key::PageUp,
                    81 => Key::PageDown,
                    83 => Key::Delete,
                    _ => continue,
                },
                3 | 27 | 65535 => Key::Back,
                13 => Key::Enter,
                8 => Key::Delete,
                0xd800..=0xdbff => {
                    let tail = unsafe { _getwch() };
                    Key::Char(
                        char::decode_utf16([c, tail])
                            .next()
                            .unwrap()
                            .unwrap_or(char::REPLACEMENT_CHARACTER),
                    )
                }
                v if v >= 32 => {
                    Key::Char(char::from_u32(v as u32).unwrap_or(char::REPLACEMENT_CHARACTER))
                }
                _ => continue,
            };
        }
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
