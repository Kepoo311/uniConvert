//! State aplikasi yang dibagikan ke seluruh command.

use std::sync::{Arc, Mutex};
use uniconvert_core::{QueueControl, Registry};

/// State global aplikasi.
///
/// Registry dibuat sekali saat startup (murah) dan tidak berubah selama
/// aplikasi berjalan. Kendali antrean hanya ada selama sebuah antrean berjalan.
pub struct AppState {
    /// Registry converter yang tersedia.
    pub registry: Arc<Registry>,
    antrean: Mutex<Option<QueueControl>>,
}

impl AppState {
    /// State baru tanpa antrean yang berjalan.
    pub fn new(registry: Arc<Registry>) -> Self {
        Self {
            registry,
            antrean: Mutex::new(None),
        }
    }

    /// Kendali antrean yang sedang berjalan, bila ada.
    pub fn antrean_aktif(&self) -> Option<QueueControl> {
        self.antrean
            .lock()
            .unwrap_or_else(|racun| racun.into_inner())
            .clone()
    }

    /// Menyimpan (atau menghapus) kendali antrean yang berjalan.
    pub fn set_antrean(&self, control: Option<QueueControl>) {
        let mut slot = self
            .antrean
            .lock()
            .unwrap_or_else(|racun| racun.into_inner());
        *slot = control;
    }
}

#[cfg(test)]
mod tests {
    use super::AppState;
    use std::sync::Arc;
    use uniconvert_core::{QueueControl, Registry};

    #[test]
    fn antrean_awal_kosong_lalu_terisi_dan_dikosongkan() {
        let state = AppState::new(Arc::new(Registry::new()));
        assert!(state.antrean_aktif().is_none());

        let control = QueueControl::new();
        state.set_antrean(Some(control.clone()));
        let aktif = state.antrean_aktif().expect("antrean aktif");
        assert!(!aktif.is_cancelled());

        aktif.cancel();
        assert!(
            control.is_cancelled(),
            "kendali yang dibagikan harus melihat pembatalan"
        );

        state.set_antrean(None);
        assert!(state.antrean_aktif().is_none());
    }
}
