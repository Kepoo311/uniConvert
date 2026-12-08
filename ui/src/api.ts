// Panggilan IPC bertipe ke backend Rust.
//
// Tipe data berasal dari struct Rust (dibuat oleh ts-rs ke ./bindings), jadi
// kontraknya tidak pernah disalin manual. Nama command sama dengan nama fungsi
// Rust pada src-tauri (PRD 6.5).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

import type { ConvertJob } from "./bindings/ConvertJob";
import type { ConvertOutput } from "./bindings/ConvertOutput";
import type { Format } from "./bindings/Format";
import type { JobProgressEvent } from "./bindings/JobProgressEvent";
import type { QueueDefaults } from "./bindings/QueueDefaults";
import type { QueueItemUpdate } from "./bindings/QueueItemUpdate";
import type { QueueRequest } from "./bindings/QueueRequest";
import type { QueueSummary } from "./bindings/QueueSummary";
import type { TargetsResult } from "./bindings/TargetsResult";
import type { UpdateInfo } from "./bindings/UpdateInfo";
import type { UpdateProgress } from "./bindings/UpdateProgress";
import type { UpdateStatus } from "./bindings/UpdateStatus";

/** Format masukan yang terdeteksi beserta target konversi yang valid. */
export function listTargets(path: string): Promise<TargetsResult> {
  return invoke<TargetsResult>("list_targets", { path });
}

/** Menjalankan satu pekerjaan konversi. */
export function convertFile(job: ConvertJob): Promise<ConvertOutput> {
  return invoke<ConvertOutput>("convert_file", { job });
}

/** Menggabungkan banyak berkas menjadi satu PDF (FR-07). */
export function mergePdfs(job: ConvertJob): Promise<ConvertOutput> {
  return invoke<ConvertOutput>("merge_pdfs", { job });
}

/** Format masukan yang bisa digabung menjadi satu PDF. */
export function listMergeInputs(): Promise<Format[]> {
  return invoke<Format[]>("list_merge_inputs");
}

/** Berlangganan progres pekerjaan (event `job-progress`). */
export function onJobProgress(
  handler: (event: JobProgressEvent) => void,
): Promise<UnlistenFn> {
  return listen<JobProgressEvent>("job-progress", (event) => handler(event.payload));
}

/** Nilai bawaan antrean: jumlah pekerja, batas berkas, pola nama. */
export function queueDefaults(): Promise<QueueDefaults> {
  return invoke<QueueDefaults>("queue_defaults");
}

/** Memulai antrean; hasil dilaporkan lewat event, bukan nilai kembali. */
export function startQueue(request: QueueRequest): Promise<void> {
  return invoke<void>("start_queue", { request });
}

/** Menahan pekerjaan baru pada antrean yang berjalan. */
export function pauseQueue(): Promise<boolean> {
  return invoke<boolean>("pause_queue");
}

/** Melanjutkan antrean setelah jeda. */
export function resumeQueue(): Promise<boolean> {
  return invoke<boolean>("resume_queue");
}

/** Membatalkan antrean yang berjalan. */
export function cancelQueue(): Promise<boolean> {
  return invoke<boolean>("cancel_queue");
}

/** Berlangganan status satu item antrean (event `queue-item`). */
export function onQueueItem(
  handler: (event: QueueItemUpdate) => void,
): Promise<UnlistenFn> {
  return listen<QueueItemUpdate>("queue-item", (event) => handler(event.payload));
}

/** Berlangganan ringkasan akhir antrean (event `queue-finished`). */
export function onQueueFinished(
  handler: (summary: QueueSummary) => void,
): Promise<UnlistenFn> {
  return listen<QueueSummary>("queue-finished", (event) => handler(event.payload));
}

/** Versi terpasang dan pembaruan tertunda (tanpa akses jaringan). */
export function updateStatus(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("update_status");
}

/** Memeriksa pembaruan; tidak pernah memasang apa pun sendiri. */
export function checkUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("check_update");
}

/** Memasang pembaruan yang sudah ditemukan (dipanggil hanya setelah setuju). */
export function installUpdate(): Promise<void> {
  return invoke<void>("install_update");
}

/** Menunda pembaruan ("nanti"). */
export function dismissUpdate(): Promise<boolean> {
  return invoke<boolean>("dismiss_update");
}

/** Berlangganan pengumuman pembaruan (event `update-available`). */
export function onUpdateAvailable(
  handler: (info: UpdateInfo) => void,
): Promise<UnlistenFn> {
  return listen<UpdateInfo>("update-available", (event) => handler(event.payload));
}

/** Berlangganan progres unduh paket pembaruan (event `update-progress`). */
export function onUpdateProgress(
  handler: (progress: UpdateProgress) => void,
): Promise<UnlistenFn> {
  return listen<UpdateProgress>("update-progress", (event) => handler(event.payload));
}

/** Berlangganan berkas yang dijatuhkan ke jendela aplikasi. */
export function onDragDrop(handler: (paths: string[]) => void): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "drop") {
      handler(event.payload.paths);
    }
  });
}

/** Dialog pemilih berkas (FR-01). */
export async function pickFile(): Promise<string | null> {
  const hasil = await open({
    multiple: false,
    directory: false,
    title: "Pilih berkas untuk dikonversi",
  });
  return typeof hasil === "string" ? hasil : null;
}

/** Dialog pemilih beberapa berkas (FR-07: gabung banyak berkas). */
export async function pickFiles(): Promise<string[]> {
  const hasil = await open({
    multiple: true,
    directory: false,
    title: "Pilih berkas PDF atau gambar untuk digabung",
  });
  if (Array.isArray(hasil)) {
    return hasil;
  }
  return typeof hasil === "string" ? [hasil] : [];
}

/** Dialog pemilih folder tujuan (FR-05, versi sederhana). */
export async function pickOutputDir(): Promise<string | null> {
  const hasil = await open({
    multiple: false,
    directory: true,
    title: "Pilih folder hasil konversi",
  });
  return typeof hasil === "string" ? hasil : null;
}

/** Folder induk sebuah jalur (mendukung pemisah Windows dan POSIX). */
export function parentDir(path: string): string {
  const potong = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return potong > 0 ? path.slice(0, potong) : path;
}

/** Nama berkas tanpa folder. */
export function baseName(path: string): string {
  const potong = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return potong >= 0 ? path.slice(potong + 1) : path;
}

/** Mengambil pesan yang layak tampil dari nilai error apa pun. */
export function pesanError(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (typeof error === "object" && error !== null && "message" in error) {
    const pesan = (error as { message?: unknown }).message;
    if (typeof pesan === "string") {
      return pesan;
    }
  }
  return "Terjadi kesalahan yang tidak dikenal.";
}
