//! What Skia makes of a glyph's coverage before it is blended: `SkMaskGamma.cpp`, for the numbers that Chrome 159.0.8154.112 is built with
//! on Linux (`skia/BUILD.gn`), a contrast of 0.2 and an exponent of 1.2.
//!
//! Residual. Not covered: the numbers of Windows and macOS, where Chrome smooths text by other ones, and by the system's own. The next diff
//! builds: these, measured there. Absence shows as: text there that is as dark as on Linux.

use crate::path::Area;
use crate::rows::Sink;
use std::sync::OnceLock;

type Table = [u8; 256];

/// How many brightnesses of a colour are told apart.
const TABLES: usize = 8;

/// SkTMaskGamma_build_correcting_lut: the blend goes by bytes and not by light, which this undoes, for a ground that is as dark as the
/// colour is bright.
fn table(brightness: u8) -> Table {
    /// As SkScalerContextRec keeps them, in 255 and in 64 parts.
    const CONTRAST: f64 = 51.0 / 255.0;
    const EXPONENT: f64 = 76.0 / 64.0;
    let light = |v: f64| math::pow(v, EXPONENT);
    let own = f64::from(brightness) / 255.0;
    let ground = 1.0 - own;
    let contrast = CONTRAST * light(ground);
    std::array::from_fn(|cover| {
        let cover = cover as f64 / 255.0;
        let cover = cover + (1.0 - cover) * contrast * cover;
        let whole = light(own) * cover + light(ground) * (1.0 - cover);
        let blended = math::pow(whole, 1.0 / EXPONENT);
        (255.0 * (blended - ground) / (own - ground) + 0.5) as u8
    })
}

/// The three bits that are kept of a brightness, as one of 255 parts.
fn canonical(bits: u8) -> u8 {
    bits << 5 | bits << 2 | bits >> 1
}

/// The table for text of this colour.
fn of([r, g, b, _]: [u8; 4]) -> &'static Table {
    static ALL: OnceLock<[Table; TABLES]> = OnceLock::new();
    let all = ALL.get_or_init(|| std::array::from_fn(|of| table(canonical(of as u8))));
    // SkComputeLuminance, of the channels that SkScalerContextRec keeps.
    let [r, g, b] = [r, g, b].map(|v| canonical(v >> 5));
    let brightness = (u32::from(r) * 54 + u32::from(g) * 183 + u32::from(b) * 19) >> 8;
    &all[brightness as usize >> 5]
}

/// Changes the coverage of a glyph of a colour.
pub struct Toned<'s> {
    table: &'static Table,
    sink: &'s mut dyn Sink,
}

impl<'s> Toned<'s> {
    pub fn new(color: [u8; 4], sink: &'s mut dyn Sink) -> Toned<'s> {
        let table = of(color);
        Toned { table, sink }
    }
}

impl Sink for Toned<'_> {
    fn row(&mut self, x: i32, y: i32, cover: &[u8]) {
        let cover: Vec<u8> = cover
            .iter()
            .map(|of| self.table[usize::from(*of)])
            .collect();
        self.sink.row(x, y, &cover);
    }

    fn block(&mut self, area: Area, cover: u8) {
        self.sink.block(area, self.table[usize::from(cover)]);
    }

    fn pair(&mut self, x: i32, y: i32, cover: [u8; 2]) {
        self.row(x, y, &cover);
    }
}
