//! Registry converter: tabel pemetaan langsung pasangan format → converter,
//! ditambah pencarian converter untuk operasi banyak-ke-satu (merge PDF).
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
    converters: Vec<Arc<dyn Converter>>,
}

impl Registry {
    /// Registry kosong.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mendaftarkan sebuah converter.
    ///
    /// Pasangan format masuk ke tabel pemetaan; converter-nya sendiri disimpan
    /// agar operasi merge bisa ditemukan walau tidak punya pasangan format
    /// satu-ke-satu.
    pub fn register(&mut self, converter: Arc<dyn Converter>) {
        if self
            .converters
            .iter()
            .any(|terdaftar| Arc::ptr_eq(terdaftar, &converter))
        {
            return;
        }

        for capability in converter.capabilities() {
            self.entries.push(Entry {
                capability,
                converter: Arc::clone(&converter),
            });
        }
        self.converters.push(converter);
    }

    /// Converter yang menangani pasangan format ini, bila ada.
    pub fn find(&self, from: Format, to: Format) -> Option<Arc<dyn Converter>> {
        self.entries
            .iter()
            .find(|entry| entry.capability.from == from && entry.capability.to == to)
            .map(|entry| Arc::clone(&entry.converter))
    }

    /// Converter yang bisa menangani `JobOp::Merge`, bila ada.
    pub fn find_merge(&self) -> Option<Arc<dyn Converter>> {
        self.converters
            .iter()
            .find(|converter| converter.supports_merge())
            .map(Arc::clone)
    }

    /// Format masukan yang boleh digabung menjadi satu PDF.
    pub fn merge_inputs(&self) -> Vec<Format> {
        let mut format: Vec<Format> = self
            .converters
            .iter()
            .filter(|converter| converter.supports_merge())
            .flat_map(|converter| converter.merge_inputs())
            .collect();
        format.sort();
        format.dedup();
        format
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

    /// `true` bila belum ada pasangan format yang terdaftar.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Jumlah converter yang terdaftar.
    pub fn converter_count(&self) -> usize {
        self.converters.len()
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

    fn registry_dengan_merge() -> Registry {
        let mut registry = Registry::new();
        registry.register(Arc::new(
            StubConverter::new(Vec::new()).with_merge(vec![Format::Jpg, Format::Pdf]),
        ));
        registry
    }

    #[test]
    fn registry_baru_kosong() {
        let registry = Registry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
        assert_eq!(registry.converter_count(), 0);
        assert!(registry.capabilities().is_empty());
        assert!(registry.find_merge().is_none());
        assert!(registry.merge_inputs().is_empty());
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
        assert_eq!(
            registry.targets_for(Format::Png),
            vec![Format::Jpg, Format::Pdf]
        );
        assert!(registry.targets_for(Format::Gif).is_empty());
    }

    #[test]
    fn capability_dihitung_per_pasangan_dan_converter_terpisah() {
        let registry = registry_contoh();
        assert_eq!(registry.len(), 3);
        assert_eq!(registry.converter_count(), 2);
    }

    #[test]
    fn converter_tanpa_capability_tetap_bisa_menangani_merge() {
        let registry = registry_dengan_merge();
        assert!(registry.is_empty());
        assert_eq!(registry.converter_count(), 1);
        assert!(registry.find_merge().is_some());
        assert_eq!(
            registry.merge_inputs(),
            vec![Format::Jpg, Format::Pdf],
            "format merge terurut dan unik"
        );
    }

    #[test]
    fn pendaftaran_ganda_tidak_menggandakan_converter() {
        let mut registry = Registry::new();
        let converter: Arc<dyn crate::Converter> =
            Arc::new(StubConverter::new(vec![Capability::new(
                Format::Jpg,
                Format::Png,
            )]));
        registry.register(Arc::clone(&converter));
        registry.register(converter);
        assert_eq!(registry.converter_count(), 1);
        assert_eq!(registry.len(), 1);
    }
}
