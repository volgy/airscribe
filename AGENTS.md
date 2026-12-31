# Airscribe

Keep this file concise and current. Update it alongside changes to lasting project decisions or development workflows. Leave implementation details and tutorials in [README.md](README.md) and [docs/](docs/).

- Airscribe is a native Rust/egui receiver and teaching tool. Keep the path from I/Q samples to decoded aircraft data easy to explore.
- ADS-B is the surveillance application. Use **1090ES** (1090 MHz) and **UAT** (978 MHz) for the data links in code, UI and documentation.
- Use [the shared theme](src/ui/theme.rs). Use mint for the logo and 1090ES, blue for UAT, deep yellow for Live and yellow-green for Simulation. Tint link filters and packet selections by link. Give I and Q their own colors on both links (lemon and rose).
- Support either link alone or both concurrently in live and simulation. A single link uses RTL #0 by default and skips probing. Keep USB reads and DSP off the UI thread and bound the queues.
- Preserve offline simulation through the same DSP and decoders as live reception. Clearly distinguish simulated data from live traffic.
- Watch the RTL-SDR count in the background only while the chooser is open. Only live startup may open radios, probe paths or enable bias. Never reassign running radios automatically. Keep simulation independent of USB and preserve explicit CLI choices, bias-on and Airscribe AGC defaults. See [hardware setup](README.md#run).
- Keep maps offline except for explicit online address searches. Refresh [map data](README.md#updating-the-offline-map) separately from Cargo builds.
- Store [local preferences](README.md#local-preferences) through `src/ui/preferences.rs`. Persist applied map settings and Field Guide text size. Keep search queries, temporary view changes and receiver settings out of the file.
- Keep Field Guide prose in the [Markdown chapters](docs/index.md) shared by GitHub and the offline reader. Keep interactive figures aligned with the [static plots](README.md#editing-the-field-guide).
- Packaging is deferred. The application ID is `com.volgy.airscribe`.
- Airscribe uses `GPL-3.0-only`. Preserve third-party license notices when distributing assets.

## Development

Run `cargo run --release -- --simulation` for simulation. Check UI changes at the minimum window size and at the default size.

For Rust changes, run `cargo fmt --check`, `cargo test --release` and `cargo clippy --release --all-targets -- -D warnings`.

At each meaningful checkpoint, run the relevant checks, commit the completed work, push it and verify the remote branch. Leave unrelated changes untouched.
