use std::{fs, io::Write, path::Path};

use helligkeit_ddc::edid::HEADER;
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
/// sudo ./target/debug/i2c_probe | hexdump -C
/// ```
///
/// results in:
///
/// ```text
/// 00000000  00 ff ff ff ff ff ff 00  06 b3 af 24 45 17 01 00  |...........$E...|
/// 00000010  0f 1e 01 03 80 35 1e 78  2a 51 b5 a4 54 4f a0 26  |.....5.x*Q..TO.&|
/// 00000020  0d 50 54 bf cf 00 81 40  81 80 95 00 71 4f 81 c0  |.PT....@....qO..|
/// 00000030  b3 00 01 01 01 01 02 3a  80 18 71 38 2d 40 58 2c  |.......:..q8-@X,|
/// 00000040  45 00 0f 28 21 00 00 1e  fc 7e 80 88 70 38 12 40  |E..(!....~..p8.@|
/// 00000050  18 20 35 00 0f 28 21 00  00 1e 00 00 00 fd 00 30  |. 5..(!........0|
/// 00000060  90 1e b4 22 00 0a 20 20  20 20 20 20 00 00 00 fc  |..."..      ....|
/// 00000070  00 41 53 55 53 20 56 50  32 34 39 0a 20 20 01 2b  |.ASUS VP249.  .+|
/// 00000080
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

        // checksum: sum over bytes == 0 mod 256
        if edid.iter().fold(0u8, |acc, b| acc.wrapping_add(*b)) != 0 {
            skip!("{}: bad EDID checksum", path.display())
        }

        // label on stderr so stdout stays raw EDID for hexdump
        eprintln!("{}:", path.display());
        std::io::stdout().write_all(&edid)?
    }

    Ok(())
}
