//! Pasangan format (dari → ke) yang didukung sebuah converter (PRD 6.4).

use crate::Format;
use serde::{Deserialize, Serialize};

/// Satu pasangan konversi yang bisa dikerjakan converter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Capability {
    /// Format masukan.
    pub from: Format,
    /// Format keluaran.
    pub to: Format,
}

impl Capability {
    /// Membuat pasangan capability.
    pub const fn new(from: Format, to: Format) -> Self {
        Self { from, to }
    }
}

#[cfg(test)]
mod tests {
    use super::Capability;
    use crate::Format;

    #[test]
    fn capability_menyimpan_pasangan_format() {
        let capability = Capability::new(Format::Jpg, Format::Png);
        assert_eq!(capability.from, Format::Jpg);
        assert_eq!(capability.to, Format::Png);
    }

    #[test]
    fn capability_diserialisasi_sebagai_objek_biasa() {
        let capability = Capability::new(Format::Jpg, Format::Png);
        let json = serde_json::to_string(&capability).expect("serialisasi capability");
        assert_eq!(json, r#"{"from":"jpg","to":"png"}"#);
    }
}
