//! Perkakas bantu untuk tes: direktori sementara yang membersihkan diri dan
//! converter palsu yang menulis berkas tanpa benar-benar mengonversi.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Direktori sementara unik di dalam tempdir sistem.
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub(crate) fn new(label: &str) -> Self {
        let unik = format!(
            "uniconvert-test-{}-{}-{}",
            label,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unik);
        std::fs::create_dir_all(&path).expect("buat direktori uji");
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Converter palsu untuk tes.
pub(crate) struct StubConverter {
    capabilities: Vec<crate::Capability>,
    requires: Option<crate::Component>,
    merge: bool,
    merge_inputs: Vec<crate::Format>,
}

impl StubConverter {
    pub(crate) fn new(capabilities: Vec<crate::Capability>) -> Self {
        Self {
            capabilities,
            requires: None,
            merge: false,
            merge_inputs: Vec::new(),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn with_requirement(mut self, component: crate::Component) -> Self {
        self.requires = Some(component);
        self
    }

    pub(crate) fn with_merge(mut self, inputs: Vec<crate::Format>) -> Self {
        self.merge = true;
        self.merge_inputs = inputs;
        self
    }

    fn nama_hasil(job: &crate::ConvertJob, pertama: &Path) -> Result<String, crate::ConvertError> {
        match job.op {
            crate::JobOp::Convert { target, .. } => {
                let jalur = crate::convert_output_path(job, pertama, target)?;
                let nama = jalur
                    .file_name()
                    .and_then(|nama| nama.to_str())
                    .ok_or_else(|| crate::ConvertError::Internal {
                        reason: format!("nama hasil tidak valid: {}", jalur.display()),
                    })?;
                Ok(nama.to_string())
            }
            crate::JobOp::Merge { .. } => Ok(job.merge_output_name().to_string()),
        }
    }
}

#[async_trait::async_trait]
impl crate::Converter for StubConverter {
    fn capabilities(&self) -> Vec<crate::Capability> {
        self.capabilities.clone()
    }

    fn requires(&self) -> Option<crate::Component> {
        self.requires
    }

    fn supports_merge(&self) -> bool {
        self.merge
    }

    fn merge_inputs(&self) -> Vec<crate::Format> {
        self.merge_inputs.clone()
    }

    async fn convert(
        &self,
        job: &crate::ConvertJob,
        progress: crate::ProgressSender,
        cancel: crate::CancellationToken,
    ) -> Result<crate::ConvertOutput, crate::ConvertError> {
        let started = std::time::Instant::now();

        if cancel.is_cancelled() {
            return Err(crate::ConvertError::Cancelled);
        }

        let pertama = job
            .inputs
            .first()
            .map(PathBuf::from)
            .ok_or(crate::ConvertError::InvalidInputCount { count: 0 })?;
        let output = Path::new(&job.output_dir).join(Self::nama_hasil(job, &pertama)?);

        progress.send(crate::Progress::new(&job.id, 50.0, "stub"));

        let bytes_written = crate::atomic_write(&output, |writer| {
            use std::io::Write;
            writer.write_all(b"stub-output")?;
            Ok(())
        })?;

        Ok(crate::ConvertOutput {
            output_path: output.display().to_string(),
            bytes_written,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
    }
}
