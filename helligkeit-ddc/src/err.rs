use std::{fmt::Display, io};

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    /// input was too short, must be at least N bytes long
    TooShort {
        n: usize,
        got: usize,
    },
    /// magic doesnt match, got holds the bytes read in place of the header
    BadHeader {
        got: Vec<u8>,
    },
    /// checksum doesnt match, for edid expected is 0 and got the byte sum, for
    /// ddc/ci expected is the checksum byte of the reply and got the computed xor
    BadChecksum {
        expected: u8,
        got: u8,
    },
}

impl Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::TooShort { n, got } => {
                write!(f, "too short, need at least {n} bytes, got {got}")
            }
            Kind::BadHeader { got } => write!(f, "bad header, got {got:02x?}"),
            Kind::BadChecksum { expected, got } => {
                write!(f, "bad checksum, expected {expected:#04x}, got {got:#04x}")
            }
        }
    }
}

impl From<Kind> for io::Error {
    fn from(k: Kind) -> Self {
        io::Error::new(io::ErrorKind::InvalidData, format!("{k}"))
    }
}
