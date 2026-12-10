use crate::err;

pub const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
const MIN_SIZE: usize = 128;

/// edid structure
///
/// taken from <https://github.com/torvalds/linux/blob/master/include/drm/drm_edid.h#L291>
#[repr(C)]
pub struct Edid {
    pub product_id: ProductId,
    pub name: Option<String>,
}

#[repr(C, packed)]
pub struct ProductId {
    pub manufacturer: [u8; 2],
    pub product_code: u16,
    pub serial: u32,
}

impl Edid {
    /// [Edid::name] or, if the monitor has no name descriptor, fallback is
    /// manufacturer and product code (`DEL-a1d0`)
    pub fn display_name(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }

        // idk, just id fallback? :)
        let id = u16::from_be_bytes(self.product_id.manufacturer);
        let mfg: String = [id >> 10, id >> 5, id]
            .iter()
            .map(|c| (b'@' + (c & 0x1f) as u8) as char)
            .collect();

        format!("{mfg}-{:04x}", { self.product_id.product_code })
    }
}

impl TryFrom<&[u8]> for Edid {
    type Error = err::Kind;

    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let b: &[u8; MIN_SIZE] = value
            .get(..MIN_SIZE)
            .and_then(|s| s.try_into().ok())
            .ok_or(err::Kind::TooShort {
                n: MIN_SIZE,
                got: value.len(),
            })?;

        let h = &b[..HEADER.len()];
        if h != HEADER {
            return Err(err::Kind::BadHeader { got: h.to_vec() });
        }

        let sum = b.iter().fold(0u8, |acc, x| acc.wrapping_add(*x));
        if sum != 0 {
            return Err(err::Kind::BadChecksum {
                expected: 0,
                got: sum,
            });
        }

        let product_id = ProductId {
            manufacturer: [b[8], b[9]],
            product_code: u16::from_le_bytes([b[10], b[11]]),
            serial: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        };

        let mut name = None;
        for desc in b[54..126].chunks_exact(18) {
            // 00 prefix means we have found some kind of text
            if let [0, 0, _, 0xfc, _, text @ ..] = desc {
                // name seems to end on newline
                let text = text.split(|&c| c == b'\n').next().unwrap_or_default();
                name = Some(String::from_utf8_lossy(text).into_owned());
                break;
            }
        }

        Ok(Self { product_id, name })
    }
}

#[cfg(test)]
mod tests {
    use super::Edid;

    /// DELL S2722QC via usbc, from /sys/class/drm/card1-DP-1/edid
    const DELL: [u8; 128] = [
        0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x10, 0xac, 0xd0, 0xa1, 0x4c, 0x47, 0x49,
        0x30, 0x25, 0x22, 0x01, 0x04, 0xb5, 0x3c, 0x22, 0x78, 0x3b, 0x50, 0x95, 0xa8, 0x54, 0x4e,
        0xa5, 0x26, 0x0f, 0x50, 0x54, 0xa5, 0x4b, 0x00, 0x71, 0x4f, 0x81, 0x80, 0xa9, 0xc0, 0xa9,
        0x40, 0xd1, 0xc0, 0xe1, 0x00, 0x01, 0x01, 0x01, 0x01, 0x4d, 0xd0, 0x00, 0xa0, 0xf0, 0x70,
        0x3e, 0x80, 0x30, 0x20, 0x35, 0x00, 0x55, 0x50, 0x21, 0x00, 0x00, 0x1a, 0x00, 0x00, 0x00,
        0xff, 0x00, 0x31, 0x39, 0x53, 0x30, 0x4a, 0x32, 0x34, 0x0a, 0x20, 0x20, 0x20, 0x20, 0x20,
        0x00, 0x00, 0x00, 0xfc, 0x00, 0x44, 0x45, 0x4c, 0x4c, 0x20, 0x53, 0x32, 0x37, 0x32, 0x32,
        0x51, 0x43, 0x0a, 0x00, 0x00, 0x00, 0xfd, 0x00, 0x28, 0x3c, 0x89, 0x89, 0x3c, 0x01, 0x0a,
        0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x01, 0x99,
    ];

    /// ASUS VP249, from the doc comment of examples/probe.rs
    const ASUS: [u8; 128] = [
        0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x06, 0xb3, 0xaf, 0x24, 0x45, 0x17, 0x01,
        0x00, 0x0f, 0x1e, 0x01, 0x03, 0x80, 0x35, 0x1e, 0x78, 0x2a, 0x51, 0xb5, 0xa4, 0x54, 0x4f,
        0xa0, 0x26, 0x0d, 0x50, 0x54, 0xbf, 0xcf, 0x00, 0x81, 0x40, 0x81, 0x80, 0x95, 0x00, 0x71,
        0x4f, 0x81, 0xc0, 0xb3, 0x00, 0x01, 0x01, 0x01, 0x01, 0x02, 0x3a, 0x80, 0x18, 0x71, 0x38,
        0x2d, 0x40, 0x58, 0x2c, 0x45, 0x00, 0x0f, 0x28, 0x21, 0x00, 0x00, 0x1e, 0xfc, 0x7e, 0x80,
        0x88, 0x70, 0x38, 0x12, 0x40, 0x18, 0x20, 0x35, 0x00, 0x0f, 0x28, 0x21, 0x00, 0x00, 0x1e,
        0x00, 0x00, 0x00, 0xfd, 0x00, 0x30, 0x90, 0x1e, 0xb4, 0x22, 0x00, 0x0a, 0x20, 0x20, 0x20,
        0x20, 0x20, 0x20, 0x00, 0x00, 0x00, 0xfc, 0x00, 0x41, 0x53, 0x55, 0x53, 0x20, 0x56, 0x50,
        0x32, 0x34, 0x39, 0x0a, 0x20, 0x20, 0x01, 0x2b,
    ];

    #[test]
    fn dell() {
        let edid = Edid::try_from(&DELL[..]).unwrap();
        // ProductId is packed, so fields are copied out with {} instead of borrowed
        assert_eq!({ edid.product_id.manufacturer }, [0x10, 0xac]);
        assert_eq!({ edid.product_id.product_code }, 0xa1d0);
        assert_eq!({ edid.product_id.serial }, 0x3049474c);
        assert_eq!(edid.name.as_deref(), Some("DELL S2722QC"));
    }

    #[test]
    fn asus() {
        let edid = Edid::try_from(&ASUS[..]).unwrap();
        assert_eq!({ edid.product_id.manufacturer }, [0x06, 0xb3]);
        assert_eq!({ edid.product_id.product_code }, 0x24af);
        assert_eq!({ edid.product_id.serial }, 0x00011745);
        // name descriptor is the last one at 108, not 90 like the dell
        assert_eq!(edid.name.as_deref(), Some("ASUS VP249"));
    }

    #[test]
    fn no_name() {
        let mut bytes = DELL;
        // turn the 0xfc name descriptor at 90 into a dummy (0x10) and keep the checksum valid
        bytes[90 + 3] = 0x10;
        bytes[127] = bytes[127].wrapping_add(0xfc - 0x10);
        let edid = Edid::try_from(&bytes[..]).unwrap();
        assert_eq!(edid.name, None);
        assert_eq!(edid.display_name(), "DEL-a1d0");
    }

    #[test]
    fn bad_header() {
        let mut bytes = DELL;
        bytes[0] = 0xff;
        assert!(Edid::try_from(&bytes[..]).is_err());
    }

    #[test]
    fn too_short() {
        assert!(Edid::try_from(&DELL[..64]).is_err());
        assert!(Edid::try_from(&[][..]).is_err());
    }
}
