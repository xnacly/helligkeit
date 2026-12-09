use std::{fs, path::Path};

use helligkeit_ddc::edid::{Edid, HEADER};
use helligkeit_i2c::Dev;

/// report to stderr and move on to the next bus
macro_rules! skip {
    ($($arg:tt)*) => {{
        eprintln!($($arg)*);
        continue;
    }};
}

/// executable via:
///
/// ```shell
/// cargo build -p helligkeit-examples
/// sudo ./target/debug/ddc_probe
/// ```
///
/// results in:
///
/// ```text
/// /dev/i2c-15: DELL S2722QC
/// ```
fn main() -> std::io::Result<()> {
    let mut edid = [0u8; 128];
    let mut buf = [0u8; 8];

    for path in fs::read_dir("/sys/class/drm")?
        .flatten() // only care about successful dir enum
        // only connectors with a ddc bus, so we dont write to anything but displays
        .filter_map(|f| fs::read_link(f.path().join("ddc")).ok())
        // ddc links to .../i2c-N, map to /dev/i2c-N
        .filter_map(|l| l.file_name().map(|n| Path::new("/dev").join(n)))
    {
        let dev = match Dev::start(&path) {
            Ok(dev) => dev,
            Err(e) => skip!("{}: open: {e}", path.display()),
        };

        // first fetch 8 bytes
        if let Err(e) = dev.write_read(0x50, &[0x00], &mut buf) {
            skip!("{}: read header: {e}", path.display())
        }

        // check if first 8 bytes match EDID header
        if buf != HEADER {
            skip!("{}: no EDID header", path.display())
        }

        // fetch the rest of EDID
        if let Err(e) = dev.write_read(0x50, &[0x00], &mut edid) {
            skip!("{}: read edid: {e}", path.display())
        }

        let parsed = match Edid::try_from(&edid[..]) {
            Ok(parsed) => parsed,
            Err(e) => skip!("{}: parse edid: {e}", path.display()),
        };

        println!("{}: {}", path.display(), parsed.display_name());
    }

    Ok(())
}
