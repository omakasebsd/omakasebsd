use core::fmt::{self, Write};

const ROWS: usize = 24;

pub struct Screen {
    bytes: [u8; 2048],
    used: usize,
    console: bool,
}

impl Screen {
    pub fn new() -> Self {
        Self {
            bytes: [0; 2048],
            used: 0,
            console: false,
        }
    }

    fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.used]).unwrap()
    }

    fn lines<'screen>(&'screen self, rows: &mut [&'screen str; ROWS]) -> Option<usize> {
        let mut count = 0;
        for line in self.text().lines() {
            *rows.get_mut(count)? = line;
            count += 1;
        }
        Some(count)
    }

    #[cfg(target_os = "uefi")]
    pub fn show(&self) {
        if self.console {
            return;
        }
        let mut rows = [""; ROWS];
        if let Some(count) = self.lines(&mut rows)
            && crate::display::show(&rows[..count], false).is_ok()
        {
            return;
        }
        let _ = uefi::system::with_stdout(|out| out.clear());
        uefi::print!("{}", self.text());
    }

    pub fn append(&mut self, args: fmt::Arguments<'_>) {
        let _ = self.write_fmt(args);
    }
}

impl Write for Screen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if !self.console {
            if let Some(dest) = self.bytes[self.used..].get_mut(..text.len()) {
                dest.copy_from_slice(text.as_bytes());
                self.used += text.len();
                return Ok(());
            }
            #[cfg(target_os = "uefi")]
            uefi::print!("{}", self.text());
            self.console = true;
        }
        #[cfg(target_os = "uefi")]
        uefi::print!("{text}");
        Ok(())
    }
}

#[test]
fn preserves_pcr_alignment_and_detects_oversized_pages() {
    let mut screen = Screen::new();
    for index in 0..8 {
        screen.append(format_args!("{index:02} {:064x}\n   {:064x}\n", 1, 2));
    }
    let mut rows = [""; ROWS];
    assert_eq!(screen.lines(&mut rows), Some(16));
    assert_eq!(rows[0].len(), 67);
    assert!(rows[1].starts_with("   "));
    screen.append(format_args!("{}", "line\n".repeat(9)));
    assert_eq!(screen.lines(&mut [""; ROWS]), None);
    screen.append(format_args!("{}", "x".repeat(2048)));
    assert!(screen.console);
}
