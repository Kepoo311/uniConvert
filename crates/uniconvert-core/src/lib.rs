//! UniConvert Core
//!
//! Inti aplikasi: model format, registry tabel pemetaan langsung (bukan graf
//! konversi), trait `Converter`, serta pipeline satu-job untuk Tahap 1.
//!
//! Crate ini tidak bergantung pada Tauri maupun FFmpeg sehingga bisa diuji
//! sepenuhnya tanpa UI.

#![forbid(unsafe_code)]

mod atomic;
mod cancel;
mod capability;
mod components;
mod converter;
mod detect;
mod error;
mod format;
mod job;
mod naming;
mod output;
mod pipeline;
mod progress;
mod registry;

#[cfg(test)]
mod testkit;

pub use atomic::atomic_write;
pub use cancel::{new_token, CancellationToken};
pub use capability::Capability;
pub use components::Component;
pub use converter::Converter;
pub use detect::{detect_format, DetectedFormat, DetectionSource};
pub use error::{ConvertError, Result};
pub use format::Format;
pub use job::{ConvertJob, JobOp};
pub use naming::{
    ensure_not_overwriting_input, merge_output_path, output_file_name, output_path, pdf_output_name,
};
pub use output::ConvertOutput;
pub use pipeline::{run_convert, run_merge};
pub use progress::{Progress, ProgressSender};
pub use registry::Registry;

/// Versi crate core, dipakai pada log dan halaman Tentang.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
