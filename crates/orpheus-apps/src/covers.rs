//! Home's full-size pictures (05 §6.2): 128 × 96 RGB565, the whole content
//! area. In strips, because a static larger than a 16 KiB rodata group
//! could not be paged on the player.

use orpheus_ui::Gfx;

use crate::App;

/// Pixels of a strip: 32 rows, one 8 KiB page.
const STRIP: usize = 128 * 32;

type Strip = [u16; STRIP];

/// An app's picture, top strip first.
pub struct Cover([&'static Strip; 3]);

const fn strip(raw: &[u8; 128 * 96 * 2], n: usize) -> Strip {
    let mut out = [0; STRIP];
    let mut i = 0;
    while i < STRIP {
        let at = (n * STRIP + i) * 2;
        out[i] = u16::from_le_bytes([raw[at], raw[at + 1]]);
        i += 1;
    }
    out
}

macro_rules! cover {
    ($file:literal) => {{
        const RAW: &[u8; 128 * 96 * 2] = include_bytes!($file);
        static TOP: Strip = strip(RAW, 0);
        static MIDDLE: Strip = strip(RAW, 1);
        static BOTTOM: Strip = strip(RAW, 2);
        Cover([&TOP, &MIDDLE, &BOTTOM])
    }};
}

static MUSIC: Cover = cover!("../art/home/music.rgb565");
static BLUETOOTH: Cover = cover!("../art/home/bluetooth.rgb565");
static SETTINGS: Cover = cover!("../art/home/settings.rgb565");

impl Cover {
    /// Over the content area.
    pub fn draw(&self, g: &mut Gfx<'_>) {
        let mut y = 0;
        for s in self.0 {
            g.image(0, y, 128, s);
            y += 32;
        }
    }
}

impl App {
    /// The app's full-size picture, if it has one.
    #[must_use]
    pub fn cover(self) -> Option<&'static Cover> {
        match self {
            App::Music => Some(&MUSIC),
            App::Bluetooth => Some(&BLUETOOTH),
            App::Settings => Some(&SETTINGS),
            _ => None,
        }
    }
}
