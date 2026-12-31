# Airscribe

A native Rust receiver and teaching instrument for ADS-B on two data links, 1090 MHz Extended Squitter (1090ES) and 978 MHz Universal Access Transceiver (UAT). Follow a particular aircraft back to a message, a byte, a symbol and the actual complex samples. The map, DSP, demodulators and packet decoders run locally.

![Airscribe overview in simulation](docs/overview.png)

## Run

Use a current stable Rust toolchain. `cargo run --release` opens the source chooser. While the chooser is open, Airscribe checks the RTL-SDR count in the background once a second. **Rescan** requests an immediate check. **Start Live** opens the selected radios. **Start Simulation** generates offline I/Q for both links by default. Use **Simulate** to study just one link, regardless of connected hardware. Close the chooser to read the Field Guide with reception stopped.

![Source chooser and live receiver defaults](docs/receivers.png)

**Live reception defaults to bias ON for each selected radio.** The SAWbird is optional. For a passive antenna, external power or any load that cannot accept DC, clear **Bias tee** before starting or use `--no-bias`.

| RTL-SDRs detected | Live setup |
| --- | --- |
| None | Connect a radio and the chooser updates automatically. Simulation stays available. |
| One | Choose **1090ES** (default) or **UAT** on RTL #0. |
| Two | Use **Automatic** for both links, or **Manual** to choose a radio per link or disable one. |
| Three or more | Assign one or two radios explicitly. Unassigned devices stay untouched. |

In Manual, selecting a radio already assigned to the other link swaps the two inputs or moves the radio if the destination is disabled. If a selected index disappears, the chooser keeps the draft and disables Live until the selection is valid. A change in the count never restarts or reassigns a running receiver.

USB indices can change on reconnection. A replacement between checks can leave the count unchanged. Review the assignments and bias settings before starting or restarting. A detected radio may still be busy. Airscribe reports failures on the affected channel and leaves the other running.

To skip the chooser, select the links explicitly. `--live` alone still starts both links.

| Source | Command |
| --- | --- |
| Offline simulation | `cargo run --release -- --simulation` |
| One radio, 1090ES, passive antenna | `cargo run --release -- --live --1090 --no-bias` |
| One radio, UAT, passive antenna | `cargo run --release -- --live --978 --no-bias` |
| Two RTL-SDRs powering the dual SAWbird | `cargo run --release -- --live` |
| Live with both bias tees disabled | `cargo run --release -- --live --no-bias` |

Live reception needs a local librtlsdr with bias-tee support. On macOS, Airscribe checks both Homebrew prefixes and then the system library search path. On the tested Apple Silicon Mac, the existing Homebrew installation worked.

**Power matters.** Each side of this [dual SAWbird](https://www.nooelec.com/store/downloads/dl/file/id/116/product/0/sawbird_ads_b_datasheet_revision_1.pdf) takes bias power separately. Use bias only with a compatible load on that port and no other power source. The [RTL-SDR Blog V3 guide](https://www.rtl-sdr.com/rtl-sdr-blog-v-3-dongles-user-guide/) explains the bias supply and short-circuit risk. The software requests bias off on orderly shutdown, including Ctrl-C. A disconnected device, driver failure or forced process termination can prevent cleanup. The indicator reports driver configuration, without voltage or current sensing.

**Receivers** reopens the chooser. Gain, correction and bias apply immediately to the current live setup. When you change links, device index or order, review the settings and choose **Restart Live** to apply them. Closing the dialog during reception discards pending changes. **Stop & power down** releases the active radios. Restarting clears the aircraft list, packet history, held frame and link filter.

* **One link** uses RTL #0 by default, even for UAT. For example, `--live --978 --device 1 --no-bias` uses only #1 and skips the path probe.
* **Automatic** requires band-specific filters, such as those in a dual SAWbird, to identify the two paths. Without separate filters, choose **Manual**. With both bias tees enabled, Airscribe compares 1090 MHz receive power at equal gain on live startup. The 978 MHz filter should strongly reject 1090 MHz. Airscribe assigns #1 to 1090 only if it has more than four times the power of #0. Otherwise #0 gets 1090. With either bias tee off, Automatic uses index order without probing. Manual assignments also skip the probe. Use `--normal` or `--swap` to force #0 or #1 onto 1090 MHz.
* For a headless check, append `--check 30`. For a timed graphical run with frame statistics, append `--benchmark 15`. Times are seconds including startup. FPS counts UI updates. The UI time measures the update function and excludes GPU presentation.

## Gain and command-line options

The chooser and CLI share defaults. Both channels use **Airscribe AGC** with zero frequency correction. 1090ES starts at 20.7 dB and UAT at 28.0 dB. Each controller adjusts the tuner in discrete steps as levels and clipping change. **Manual** holds a fixed setting. **RTL AGC** delegates gain to the tuner and can cause heavy clipping with a preamplifier. Watch the clip indicator in **RF analysis**. The [Field Guide](docs/receiver.md#choosing-a-gain-mode) explains the tradeoffs.

| Option | Effect |
| --- | --- |
| `--1090` / `--978` / `--both` | Select 1090ES, UAT or both links for live reception or simulation |
| `--device N` | Choose a zero-based RTL-SDR index with `--1090` or `--978` |
| `--agc` / `--tuner-agc` / `--no-agc` | Airscribe AGC, RTL tuner AGC or manual |
| `--gain DB` | Manual gain from 0 to 49.6 dB, rounded to the nearest supported R820T step |
| `--ppm N` | Integer frequency correction from −50 to +50 ppm |
| `--bias` / `--no-bias` | Request bias power on or off |
| `--normal` / `--swap` | Override automatic path assignment with both links enabled |
| `--help` | Show startup options |

Gain, AGC, correction and bias options apply to all selected radios. Append `-1090` or `-978` to target one enabled link. Options apply in order. Without a source flag these settings prefill the interactive chooser. Timed runs default to simulation and require `--live` for radio options.

```sh
cargo run --release -- --live --agc --gain-978 28 --ppm-1090 -2
cargo run --release -- --live --no-bias --normal --no-agc --check 30
cargo run --release -- --simulation --benchmark 15
```

## Explore

Mint identifies 1090ES and sky blue identifies UAT across the map, spectra, packet views and Field Guide. Deep yellow marks live reception and yellow-green marks simulation. Link filters and packet highlights follow the link color. In the complex sample plot, lemon-yellow circles show I and rose-pink squares show Q on both links. Orange draws attention to clipping or an edited bit. Coral flags errors and rejected frames.

* **Overview** shows a north-up map with projected nautical-mile rings about the map center. The simulation starts at Nashville International. Live mode centers on the first decoded aircraft position. Drag, scroll or pinch to navigate and use Fit all to recenter. Select a plane or table row to follow its packets. A circle means course is unknown. Table rows can exist without a position. Positions expire after 45 seconds and tracks after 90 seconds.
* **RF analysis** shows a 512-point Hann-windowed FFT, smoothed mean power, a falling peak trace, phosphor density and a waterfall for each radio. Hover for frequency and level. Adjust display limits, persistence or contrast. In simulation, change noise and attenuation. In live mode, select a gain mode for each band and drag or click the ppm value to change frequency correction. Sync bit errors sets the allowable Hamming distance when searching for a UAT sync word.
* **Packet lab** keeps the newest 1,024 verified packets. Hover over the list to stabilize it, then select a frame. Space toggles Hold. Click a field to highlight its bytes and matching bits. A solid fill marks the current byte and a lighter tint marks the rest of the field. Use the arrow buttons to move across the rest of the field. Select Preamble or Sync word to see acquisition timing. Change a bit to observe error detection or correction in a copy. Resume returns to incoming traffic. Sampling continues throughout.
* **Field guide** opens an offline, searchable book. Select an antenna, explore the spectrum, move a 1090ES pulse, change the UAT carrier error or investigate aliasing. Pop out the guide to work alongside the receivers.

[Read the Airscribe Field Guide](docs/index.md) · [Try the hands-on lab](docs/teaching.md)

![Packet Lab showing a simulated UAT burst](docs/packet-lab.png)

## Centering the map

Open **Overview → Map…** and choose a center. The preview updates as you change the center, radius or layers. **Apply** saves the view. **Cancel** or Escape discards the edits.

* **Auto** centers once on the first aircraft position of a live session. This is the aircraft's position, so enter the antenna coordinates if you want distances from the receiver. Simulation centers on Nashville International (KBNA).
* **Lat / lon** accepts decimal degrees, latitude first. Use negative values for south and west.
* **Place or address** searches the bundled cities and airports as you type. Try `Nashville`, `KBNA` or `BNA`. Select a result to see its coordinates and preview the map. **Change** returns to search and **Back** restores the previous selection. Selecting an airport sets a 3 NM radius. Use **Local** or **Region** for a wider view.

![Map settings with Nashville International selected](docs/map-settings.png)

For a partial street address, include the city or region and click **Search online**. Only this action sends the search text to [Photon](https://github.com/komoot/photon#demo-server), using [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright) data. Review the match before applying it. The public server is for occasional queries and may be unavailable. Set `AIRSCRIBE_PHOTON_URL` to a compatible HTTPS search endpoint for a private deployment. Airscribe keeps the latest reply in memory. Coordinates and offline searches stay local.

The nine layer switches control borders, US counties, cities, airports, runways, rivers and lakes, North American roads, range rings and the grid. Zoom in to reveal smaller airports and runway numbers. Hover over a runway for its length. Lines connect published endpoints and widths are exaggerated for visibility. Airports without valid endpoint data have no runway drawing.

![Nashville International runway detail in Airscribe](docs/runways.png)

## Local preferences

Airscribe remembers the last map center, radius and layers saved with **Apply**. Dragging the map, zooming or using **Fit all** only changes the current view. Open **Map…** and click **Apply** to keep that view. The Field Guide saves its text size when you use **A−** or **A+**. Receiver settings and startup mode remain under the control of the chooser and command line.

The settings file is local, human-readable JSON. A saved place includes the selected name or address and coordinates so it can reopen offline. Search history stays out of the file. **Auto** saves the centering mode and waits for a fresh position in each live session.

| Platform | File |
|---|---|
| macOS | `~/Library/Application Support/com.volgy.airscribe/settings.json` |
| Linux | `$XDG_CONFIG_HOME/airscribe/settings.json`, normally `~/.config/airscribe/settings.json` |
| Windows | `%APPDATA%\volgy\airscribe\config\settings.json` |

To restore all defaults, close Airscribe and move the settings file aside. The **Reset** button in Map settings affects only the layer switches.

## Coverage and limits

| Channel | Receive path | Decoded information |
| --- | --- | --- |
| 1090ES (1090 MHz) | 2.000 MS/s, 8 µs preamble, hard PPM decisions, CRC-24, DF17/18 | Identification, common airborne altitudes, global even/odd CPR, ground velocity and vertical rate. Other type codes are classified or shown as raw data. |
| UAT (978 MHz) | 2.083333 MS/s, phase discriminator, 36-bit sync, shortened Reed–Solomon codes | Basic and long downlink state vectors, address qualifiers, selected callsigns, ground uplink deinterleaving, station header and information-frame count. |

Airscribe does not implement general Mode S surveillance decoding, Gillham altitude, surface CPR, every DF18 format, full FIS-B weather products or cross-band identity fusion. DF18 is interpreted as an extended squitter. Tracks are keyed by band and address, so rebroadcasts or non-ICAO addresses can duplicate or conflate tracks. Strong interference, overlapping packets, timing offsets and weak signals can cause missed messages. Timestamps reflect host decode time. The offline vector map uses a local flat projection, approximate data and simple longitude handling. Use for learning and observation only. Do not use for navigation or separation.

## Implementation and checks

Each live channel has a dedicated USB owner and DSP worker with an eight-block bounded queue. The display has bounded packet and spectrum queues and never waits for the next sample block. USB drops count application queue overruns. They cannot detect every possible loss inside hardware or the driver.

| Source | Purpose |
| --- | --- |
| [rtl.rs](src/rtl.rs), [engine.rs](src/engine.rs) | Native driver lifetime, radio controls and concurrent streams |
| [gain.rs](src/gain.rs), [cli.rs](src/cli.rs) | Automatic gain decisions and startup options |
| [dsp.rs](src/dsp.rs), [fec.rs](src/fec.rs) | Spectrum estimation, demodulation, validation and error correction |
| [decode.rs](src/decode.rs), [traffic.rs](src/traffic.rs) | Message fields, position pairing and track state |
| [sim.rs](src/sim.rs) | Generated traffic, modulation, channel noise and occasional correctable UAT errors |
| [ui](src/ui) | Native egui panels, embedded map and interactive experiments |

```sh
cargo test --release
cargo clippy --release --all-targets -- -D warnings
cargo fmt --check
```

Protocol references include [The 1090 Megahertz Riddle](https://mode-s.org/1090mhz/content/ads-b/3-airborne-position.html), [FlightAware dump978](https://github.com/flightaware/dump978) and the [archived UAT test vectors](https://github.com/mutability/dump978/blob/master/fec_tests.c). No external decoder executable is required.

### Editing the Field Guide

Edit the chapters linked in [the guide index](docs/index.md). Each top-level heading starts a chapter and each second-level heading starts a section. The reader in [src/ui/guide](src/ui/guide) embeds the Markdown at compile time. It renders paragraphs, inline emphasis, links, lists, code blocks and tables with two to four columns. A figure path selects its interactive counterpart. The antenna and spectrum figures read their data from the first table in their section.

Regenerate the four static plots with `python3 tools/guide_figures.py`. After editing the aircraft drawing, run `rsvg-convert docs/figures/antennas.svg -o docs/figures/antennas.png` and check the numbered hotspots in the app. The Rust tests exercise every section at three window sizes.

### Updating the offline map

Cargo embeds the committed map snapshots. Neither compilation nor launch downloads, converts or updates map data.

Before a release, refresh the airport, runway and boundary snapshot separately from the release build. Run the following from the repository root with Python 3.

```sh
python3 tools/map_detail.py --refresh
cargo test --release --locked ui::map
```

The [detail builder](tools/map_detail.py) downloads [OurAirports](https://ourairports.com/data/) airport and runway CSV files and [Natural Earth](https://www.naturalearthdata.com/downloads/10m-cultural-vectors/) country lines and US county polygons to `target/map-data`. Omit `--refresh` to rebuild offline from those cached files. Check the counts and KBNA view, then commit `assets/map-detail.json.gz` and `assets/map-date.txt` together. The date shown in Map settings is the snapshot download date, not a guarantee of currency.

Refresh the separate base map when Natural Earth changes. Place the seven 10m layers listed in [tools/map.py](tools/map.py) from [natural-earth-vector](https://github.com/nvkelso/natural-earth-vector/tree/master/geojson) in a directory as `<layer>.json`, removing the `ne_10m_` prefix. Run `python3 tools/map.py DIRECTORY` and review `assets/earth.bin`.

## License

Airscribe is licensed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`).

Offline maps use public-domain data from [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) and [OurAirports](https://ourairports.com/data/). [Barlow Semi Condensed](assets/Barlow-LICENSE.txt) and [IBM Plex Mono](assets/Plex-LICENSE.txt) are bundled under the SIL Open Font License.
