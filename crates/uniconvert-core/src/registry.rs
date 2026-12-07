//! Registry sederhana berisi tabel pemetaan langsung pasangan format → converter.
//!
//! Sesuai PRD 6.6, graf konversi multi-langkah belum dipakai pada tahap ini.

use crate::{Capability, Converter, Format};
use std::sync::Arc;

struct Entry {
    capability: Capability,
    converter: Arc<dyn Converter>,
}

/// Kumpulan converter beserta pasangan format yang masing-masing dukung.
#[derive(Default)]
pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    /// Registry kosong.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mendaftarkan seluruh capability milik sebuah converter.
    pub fn register(&mut self, converter: Arc<dyn Converter>) {
        for capability in converter.capabilities() {
            self.entries.push(Entry {
                capability,
                converter: Arc::clone(&converter),
            });
        }
    }

    /// Converter yang menangani pasangan format ini, bila ada.
    pub fn find(&self, from: Format, to: Format) -> Option<Arc<dyn Converter>> {
        self.entries
            .iter()
            .find(|entry| entry.capability.from == from && entry.capability.to == to)
            .map(|entry| Arc::clone(&entry.converter))
    }

    /// Apakah pasangan format ini didukung.
    pub fn supports(&self, from: Format, to: Format) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.capability.from == from && entry.capability.to == to)
    }

    /// Daftar format tujuan yang valid untuk sebuah format masukan (FR-03),
    /// terurut dan tanpa duplikat.
    pub fn targets_for(&self, from: Format) -> Vec<Format> {
        let mut targets: Vec<Format> = self
            .entries
            .iter()
            .filter(|entry| entry.capability.from == from)
            .map(|entry| entry.capability.to)
            .collect();
        targets.sort();
        targets.dedup();
        targets
    }

    /// Seluruh pasangan format yang tersedia.
    pub fn capabilities(&self) -> Vec<Capability> {
        self.entries.iter().map(|entry| entry.capability).collect()
    }

    /// Jumlah pasangan format yang terdaftar.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` bila belum ada converter yang terdaftar.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Registry;
    use crate::testkit::StubConverter;
    use crate::{Capability, Format};
    use std::sync::Arc;

    fn registry_contoh() -> Registry {
        let mut registry = Registry::new();
        registry.register(Arc::new(StubConverter::new(vec![
            Capability::new(Format::Jpg, Format::Png),
            Capability::new(Format::Png, Format::Jpg),
        ])));
        registry.register(Arc::new(StubConverter::new(vec![Capability::new(
            Format::Png,
            Format::Pdf,
        )])));
        registry
    }

    #[test]
    fn registry_baru_kosong() {
        let registry = Registry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
        assert!(registry.capabilities().is_empty());
    }

    #[test]
    fn converter_ditemukan_untuk_pasangan_yang_terdaftar() {
        let registry = registry_contoh();
        assert!(registry.supports(Format::Jpg, Format::Png));
        assert!(registry.find(Format::Jpg, Format::Png).is_some());
    }

    #[test]
    fn pasangan_tidak_terdaftar_tidak_ditemukan() {
        let registry = registry_contoh();
        assert!(!registry.supports(Format::Jpg, Format::Pdf));
        assert!(registry.find(Format::Jpg, Format::Pdf).is_none());
    }

    #[test]
    fn target_untuk_satu_format_terurut_dan_unik() {
        let registry = registry_contoh();
        let targets = registry.targets_for(Format::Png);
        assert_eq!(targets, vec![Format::Jpg, Format::Pdf]);
        assert!(registry.targets_for(Format::Gif).is_empty());
    }

    #[test]
    fn capability_dihitung_per_pasangan() {
        let registry = registry_contoh();
        assert_eq!(registry.len(), 3);
    }
}
