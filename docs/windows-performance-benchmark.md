# Windows performance benchmark — v0.10 baseline vs v0.11 candidate

Baseline source: 7c9a2a3b36043b8c09c9420176209cf98b29aca4 (validated workflow 48173389683). Candidate source: stabilization/v0.11.0. Use portable release executables from the corresponding builds, not installers. Record actual commit SHA, Rust version, build profile, executable hash, OS version, hardware, power mode and display scaling. No automatic workflow dispatch.

## Automated smoke benchmark

Run on an interactive Windows desktop, not a headless runner service. Close existing Novalab instances. Use only test builds and synthetic data; no real patient information. From the repository root:

```powershell
pwsh -File scripts/benchmark-windows.ps1 -BaselineExe C:\bench\v010\novalab.exe -CandidateExe C:\bench\v011\novalab.exe -Runs 5 -IdleSeconds 15
```

The script isolates each launched process's LOCALAPPDATA in a fresh temporary profile (both builds must honor that path); it does not install software or copy a live database. Each pair of launches uses the same profile to distinguish first initialization from subsequent startup. Runs alternate build order. The script closes only the process it started, and removes only its own generated profile tree. CSV contains executable hash/size, approximate window-ready latency, mean working set/private committed memory, and machine-normalized idle process CPU percentage. Window handle plus Responding is a proxy, not a guarantee of first paint or usable login. This measures the pre-login screen, not an authenticated workspace, and is not a cold OS-cache benchmark. Forced termination after failed graceful close is confined to synthetic profiles. Script not yet executed on Windows.

## Manual authenticated benchmark

Use two isolated, equivalent synthetic databases, created from the same supported fixture. Do not copy or open a production database. Disable daily backups for ordinary timing, then test backup separately. Same hardware, release build, power mode, display, renderer settings, and background load.

Record five repeated samples per scenario:
- Login through responsive Accueil (includes Argon2; separately note backup if enabled).
- Open Commandes with 100 / 1000 orders and search with a fixed query.
- Open an order with 1 / 8 / 32 prostheses.
- Open and close production history and recorded costing.
- Open a new prescription, select FDI teeth and review.
- Create an invoice and preview a multi-invoice payment.
- Create a verified backup and verify responsive progress view.
- Record authenticated idle working set, private bytes and CPU after 30 seconds; measure again after traversing all workspaces and returning home.
- Test PDF viewing/printing separately. Record peak memory with a representative multi-page invoice.

Use stopwatch/video or Windows performance tools; retain raw samples, medians and outliers. Report relative deltas only when comparable. Provisional gates (engineering choices, not standards): no reproducible idle CPU regression >0.5 machine percentage points, no >10% private memory increase or >15% median startup regression without documented rationale, no UI freeze or correctness regression. If small baseline values make percentage differences noisy, record absolute changes and repeat. No renderer/dependency changes until measured.

## Status

Benchmark protocol and script prepared. Actual results absent until both Windows executables are available. P4 implementation is complete for this first optimization pass; P4 measurement and P5 correctness/UX/security validation remain open. No release approval.
