# PULSE

Local Windows diagnostics. Find what fills a drive, see which processes are using memory, and look back at CPU, GPU and disk activity.

![PULSE Storage Explorer showing a Windows folder treemap and the coverage summary from a saved drive scan](docs/media/storage-explorer-live.jpg)

*PULSE running on Windows, zoomed into the Windows folder. The summary cards above the map describe the full saved drive scan.*

## What you can do

- **Find large files and folders.** Scan a drive or folder, drill into a treemap, and compare allocated space with logical file size. Reopen saved scans without scanning again.
- **Investigate a memory spike.** See the Windows memory breakdown and compare recorded process snapshots around a spike. Metrics that Windows or the hardware does not report are marked unavailable.
- **Look back at system activity.** Review CPU, GPU, memory, disk and network history. Samples are stored in a local SQLite database. Pause recording from any view or export a time range to CSV.

## Build and run

On Windows, install Git, WebView2, Node.js 22.12 or newer on a supported release, and the Rust MSVC toolchain with the Visual Studio C++ Build Tools and Windows SDK. Run the following in PowerShell. This builds a debug app from source, not an installer.

```powershell
git clone https://github.com/somsom786/pulse-windows-monitor.git
cd pulse-windows-monitor
npm ci
npm run tauri -- build --debug --no-bundle
.\src-tauri\target\debug\pulse.exe
```

The **PULSE** desktop window should open. In **Storage Explorer → Scan a folder…**, choose a small folder you can already read. The treemap should show which files and subfolders take the most space. Open **History** after PULSE has collected a few samples. Settings, history and saved scans live under %APPDATA%\PULSE.

## How to read a scan

Windows reports space used across the volume. PULSE separately reports the file allocation it could account for. In the scan shown above, PULSE found **1.61 TB** while Windows reported **1.67 TB** in use. The Coverage view reported **602 access errors** and kept the difference visible. Those errors are not an estimate of how many bytes were missed.

File allocation can differ from physical disk usage. Process I/O includes more than disk traffic. Some hardware sensors need an elevated LibreHardwareMonitor process on loopback; unsupported readings are not filled with zeroes.

### Audit a saved scan offline

From the repository root, run the standalone Rust tool with the [sanitized synthetic fixture](tools/scan-audit/fixtures/synthetic.json). Cargo needs the locked dependencies cached locally. This command reads only the supplied export and does not build the desktop app.

```powershell
cargo run --offline --locked --quiet --manifest-path tools/scan-audit/Cargo.toml -- tools/scan-audit/fixtures/synthetic.json
```

```text
Scan 1
Synthetic | volume | finished
Windows used (total - free): 1649267441664 B (1.50 TiB)
PULSE allocated: 1099511627776 B (1.00 TiB)
Unaccounted (used - allocated): 549755813888 B (0.50 TiB)
Access denied (5): 2
In use (32): 1
Links not followed: 1
Bytes missed at skipped or unreadable locations: unknown
```

Replace the fixture with a saved PULSE `.scan` for error reasons and link counts, or `index.json` for totals only. Append `--paths` to see recorded locations locally. Keep that output private. Only finished whole-drive scans with both readings get a signed difference. A negative value means counted allocation exceeded reported use.

**Original saved scan.** The app labels binary TiB (2^40 bytes) as TB. Windows used 1,831,623,372,800 bytes (1.67 TiB) and PULSE counted 1,774,821,564,240 allocated bytes (1.61 TiB). Subtracting before rounding leaves **56,801,808,560 bytes unexplained**. All 602 recorded errors were access denied. The 109,813 link entries were not followed and may point to data already counted elsewhere. Neither count measures missing bytes.

## Development and verification

The Windows sampler and NTFS scanner are written in Rust. Tauri connects them to a React and TypeScript interface; ECharts plots time-series data.

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

The frontend and Rust builds passed; the desktop Rust test target compiled with zero tests. Native smoke checks covered a seven-file NTFS fixture, treemap drill-down, saved scan counts, switching size modes, live sampling, history and pause/resume. The fixture checks the workflow, not full-drive performance. This verification did not cover elevated sensor collection, process termination, recycling files, or installer behavior.

[Engineering reviews](ENGINEERING_REVIEWS.md) · [Project status](PROGRESS.md) · [MIT license](LICENSE)
