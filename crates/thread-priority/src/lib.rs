//! Menurunkan prioritas thread pekerja konversi (PRD 8.3: "worker konversi
//! berjalan dengan prioritas di bawah normal agar komputer tetap responsif").
//!
//! Rust std tidak punya API prioritas thread, jadi satu-satunya cara adalah
//! memanggil `SetThreadPriority` dari Win32. Seluruh proyek memakai
//! `#![forbid(unsafe_code)]`; karenanya FFI ini **diisolasi di crate ini saja**
//! dan hanya satu fungsi yang memakai `unsafe`, dengan alasan tertulis.
//!
//! Crate lain tidak perlu tahu detail ini: cukup panggil
//! [`below_normal_this_thread`] dari dalam thread yang ingin diturunkan.

#![deny(unsafe_code)]

/// Menurunkan prioritas thread pemanggil ke *below normal*.
///
/// Mengembalikan `true` bila sistem menerima perubahan prioritas.
///
/// Pada platform non-Windows fungsi ini tidak melakukan apa pun dan
/// mengembalikan `false` (target PRD hanya Windows 10/11 x64).
#[cfg(windows)]
pub fn below_normal_this_thread() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };

    // SAFETY: `GetCurrentThread` hanya mengembalikan pseudo-handle thread yang
    // sedang berjalan (tidak pernah gagal dan tidak perlu ditutup), dan
    // `SetThreadPriority` hanya memakai handle itu tanpa menyimpan pointer.
    // Tidak ada pointer buatan kita yang diteruskan, jadi tidak ada risiko
    // memori tidak valid atau *use-after-free*.
    #[allow(unsafe_code)]
    let berhasil = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };

    berhasil != 0
}

/// Padanan untuk platform non-Windows: tidak ada yang diubah.
#[cfg(not(windows))]
pub fn below_normal_this_thread() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::below_normal_this_thread;

    #[test]
    fn pemanggilan_tidak_panic_dan_mengembalikan_keputusan_sistem() {
        // Nilai `true`/`false` bergantung pada izin sistem; yang diuji adalah
        // fungsi ini aman dipanggil dari thread mana pun.
        let hasil = below_normal_this_thread();
        if cfg!(windows) {
            assert!(hasil, "Windows harus menerima prioritas below normal");
        } else {
            assert!(!hasil);
        }
    }

    #[test]
    fn aman_dipanggil_berulang() {
        assert_eq!(below_normal_this_thread(), below_normal_this_thread());
    }
}
