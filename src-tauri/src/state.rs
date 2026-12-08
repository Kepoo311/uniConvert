//! State aplikasi yang dibagikan ke seluruh command.

use std::sync::{Arc, Mutex};
use tauri_plugin_updater::Update;
use uniconvert_core::{QueueControl, Registry};

/// State global aplikasi.
///
/// Registry dibuat sekali saat startup (murah) dan tidak berubah selama
/// aplikasi berjalan. Kendali antrean hanya ada selama sebuah antrean berjalan.
pub struct AppState {
    /// Registry converter yang tersedia.
    pub registry: Arc<Registry>,
    antrean: Mutex<Option<QueueControl>>,
    /// Pembaruan yang sudah ditemukan tetapi belum dipasang.
    pembaruan: Mutex<Option<Update>>,
}

impl AppState {
    /// State baru tanpa antrean yang berjalan dan tanpa pembaruan tertunda.
    pub fn new(registry: Arc<Registry>) -> Self {
        Self {
            registry,
            antrean: Mutex::new(None),
            pembaruan: Mutex::new(None),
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

    /// Menyimpan pembaruan yang menunggu persetujuan pengguna.
    pub fn set_pembaruan(&self, update: Option<Update>) {
        let mut slot = self
            .pembaruan
            .lock()
            .unwrap_or_else(|racun| racun.into_inner());
        *slot = update;
    }

    /// Pembaruan tertunda (bila ada) tanpa memindahkan kepemilikannya.
    pub fn pembaruan(&self) -> Option<Update> {
        self.pembaruan
            .lock()
            .unwrap_or_else(|racun| racun.into_inner())
            .clone()
    }

    /// `true` bila ada pembaruan yang menunggu dipasang.
    pub fn ada_pembaruan(&self) -> bool {
        self.pembaruan
            .lock()
            .unwrap_or_else(|racun| racun.into_inner())
            .is_some()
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
