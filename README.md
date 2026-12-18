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

## Development and verification

The Windows sampler and NTFS scanner are written in Rust. Tauri connects them to a React and TypeScript interface; ECharts plots time-series data.

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

The frontend and Rust builds passed; the Rust test target compiled with zero tests. Native smoke checks covered a seven-file NTFS fixture, treemap drill-down, saved scan counts, switching size modes, live sampling, history and pause/resume. The fixture checks the workflow, not full-drive performance. This verification did not cover elevated sensor collection, process termination, recycling files, or installer behavior.

[Engineering reviews](ENGINEERING_REVIEWS.md) · [Project status](PROGRESS.md) · [MIT license](LICENSE)
