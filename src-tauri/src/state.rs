//! State aplikasi yang dibagikan ke seluruh command.

use std::sync::Arc;
use uniconvert_core::Registry;

/// State global aplikasi.
///
/// Registry dibuat sekali saat startup (murah) dan tidak berubah selama
/// aplikasi berjalan.
pub struct AppState {
    /// Registry converter yang tersedia.
    pub registry: Arc<Registry>,
}
