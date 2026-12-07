//! Pembatalan pekerjaan.
//!
//! Dipakai sejak Tahap 1 agar tanda tangan `Converter` (PRD 6.4) tidak perlu
//! berubah saat antrean dan tombol batal hadir di Tahap 3.

pub use tokio_util::sync::CancellationToken;

/// Membuat token pembatalan baru dalam keadaan belum dibatalkan.
pub fn new_token() -> CancellationToken {
    CancellationToken::new()
}

#[cfg(test)]
mod tests {
    use super::new_token;

    #[test]
    fn token_baru_belum_dibatalkan() {
        let token = new_token();
        assert!(!token.is_cancelled());
    }

    #[test]
    fn token_yang_dibatalkan_terlihat_oleh_salinannya() {
        let token = new_token();
        let salinan = token.clone();
        token.cancel();
        assert!(salinan.is_cancelled());
    }
}
