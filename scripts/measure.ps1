# Skrip pengukuran baseline UniConvert (PRD 8.1).
#
# Mengukur: ukuran biner, ukuran installer, waktu start dingin sampai jendela
# siap, memori idle proses aplikasi sendiri, dan total termasuk WebView2.
# Jalankan setelah `npx tauri build`:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure.ps1
#
[CmdletBinding()]
param(
    [string] $Exe = '',
    [int] $Ulang = 3,
    [int] $IdleDetik = 5
)

$ErrorActionPreference = 'Stop'

$akar = $PSScriptRoot
if ([string]::IsNullOrEmpty($akar)) {
    $akar = Split-Path -Parent $PSCommandPath
}
if ([string]::IsNullOrEmpty($akar)) {
    $akar = (Get-Location).Path
}

if ([string]::IsNullOrEmpty($Exe)) {
    $Exe = Join-Path $akar '..\target\release\uniconvert.exe'
}

$exePath = (Resolve-Path -LiteralPath $Exe).Path
$exeInfo = Get-Item -LiteralPath $exePath
Write-Output ("biner_bytes={0} ({1} MiB)" -f $exeInfo.Length, [math]::Round($exeInfo.Length / 1MB, 2))

$folderBundle = Join-Path $akar '..\target\release\bundle\nsis'
$installer = Get-ChildItem -LiteralPath $folderBundle -Filter '*-setup.exe' -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
if ($null -eq $installer) {
    Write-Output 'installer_bytes=belum dibangun'
} else {
    Write-Output ("installer_bytes={0} ({1} MiB) {2}" -f $installer.Length, [math]::Round($installer.Length / 1MB, 2), $installer.Name)
}

function Get-AnakProses {
    param([int] $Induk)
    $semua = Get-CimInstance Win32_Process
    $hasil = New-Object System.Collections.ArrayList
    $antrean = New-Object System.Collections.Queue
    $antrean.Enqueue($Induk)
    while ($antrean.Count -gt 0) {
        $sekarang = $antrean.Dequeue()
        foreach ($proses in $semua) {
            if ($proses.ParentProcessId -eq $sekarang) {
                [void] $hasil.Add($proses.ProcessId)
                $antrean.Enqueue($proses.ProcessId)
            }
        }
    }
    return $hasil
}

for ($i = 1; $i -le $Ulang; $i++) {
    $stopwatch = [System.Diagnostics.Stopwatch]::StartNew()
    $proses = Start-Process -FilePath $exePath -PassThru
    $siap = $false
    while ($stopwatch.Elapsed.TotalSeconds -lt 20) {
        $proses.Refresh()
        if ($proses.MainWindowHandle -ne 0) {
            $siap = $true
            break
        }
        Start-Sleep -Milliseconds 20
    }
    $stopwatch.Stop()
    $startMs = [int] $stopwatch.Elapsed.TotalMilliseconds

    Start-Sleep -Seconds $IdleDetik
    $proses.Refresh()
    $memApp = [math]::Round($proses.WorkingSet64 / 1MB, 1)

    $memWebview = 0.0
    foreach ($anakId in (Get-AnakProses -Induk $proses.Id)) {
        $anak = Get-Process -Id $anakId -ErrorAction SilentlyContinue
        if ($null -ne $anak) {
            $memWebview += $anak.WorkingSet64
        }
    }
    $memWebview = [math]::Round($memWebview / 1MB, 1)

    Write-Output ("run={0} start_ms={1} jendela_siap={2} mem_app_mb={3} mem_webview_mb={4} mem_total_mb={5}" -f `
            $i, $startMs, $siap, $memApp, $memWebview, ($memApp + $memWebview))

    Stop-Process -Id $proses.Id -Force
    Start-Sleep -Seconds 1
}
