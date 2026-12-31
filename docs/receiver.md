# Building the receiver

A weak burst may produce a valid aircraft position and barely move the mean spectrum. A bright continuous line can dominate the display for minutes and produce no packet at all. Follow the samples through both processing paths to see why.

```text
Antenna → [filter + LNA] → tuner + ADC → complex samples
                                             │
             ┌───────────────────────────────┴──────────┐
        Hann window                                Burst search
             ↓                                          ↓
           FFT                                     Bit decisions
             ↓                                          ↓
      Power statistics                           CRC or RS check
             ↓                                          ↓
      Spectrum history                          Fields → track → map
```

Each radio runs both paths. Airscribe demodulates the time-domain samples directly. Changing the display window limits cannot change the bits. Changing tuner gain acts upstream of both paths.

## The analog front end

Start with the antenna, feed line and filter. A low-noise amplifier (LNA) near the antenna can make the noise added by later stages less important. Loss before the first amplifier costs sensitivity. Amplification after an overloaded stage cannot undo distortion.

A decibel is a ratio. For powers use 10 log₁₀(P₂/P₁). For voltages across the same impedance use 20 log₁₀(V₂/V₁). Doubling the voltage gives four times the power, about +6.02 dB. A dBm measurement refers to 1 mW. A digital full-scale reading in dBFS refers to the converter or a chosen digital normalization. Working backward to antenna power would require calibration at the actual frequency and gain.

**How many radios?** The two centers are 112 MHz apart. Each RTL-SDR samples a span of about 2 MHz in Airscribe. With one radio, choose **1090ES** or **UAT** in Receivers. To listen to both at once, use two radios. You can also try both links in simulation without hardware.

**What can USB tell us?** While **Receivers** is open, Airscribe counts connected RTL-SDRs once a second. **Rescan** checks immediately. Counting devices leaves the radios closed unless they are already running. USB indices may change when you reconnect a radio. Check the assignments and bias settings before you start. USB cannot identify which antenna or filter is on each input. With two radios, **Automatic** needs a separate filter for each band to identify the paths. A dual SAWbird is one example. Choose **Manual** if you have no band-specific filters, know the wiring or want to leave a radio free. With more than two radios, select the inputs explicitly.

**Power on the coax.** A bias tee carries DC and RF on the same coax. Airscribe defaults to bias on for each selected radio. Use it only with a compatible unpowered load. For a passive antenna or external power, clear **Bias tee** before starting or use `--no-bias`. The on-screen state reports a driver request, with no measurement of actual LNA current. The optional dual SAWbird has two separate filtered paths. See the [manufacturer's data sheet](https://www.nooelec.com/store/downloads/dl/file/id/116/product/0/sawbird_ads_b_datasheet_revision_1.pdf) and the [V3 user guide](https://www.rtl-sdr.com/rtl-sdr-blog-v-3-dongles-user-guide/).

**A practical experiment.** When both bias tees are enabled and Automatic is selected, starting live reception briefly tunes both radios to 1090 MHz at equal gain. The UAT filter should reject most of that energy. If the second device measures more than four times the power of the first, the app swaps assignments. That is about 6 dB. Index order is the fallback. This comparison is a heuristic for the filtered setup, so verify it with actual traffic.

## Choosing a gain mode

Imagine a distant aircraft just above the noise and a nearby transponder whose pulses drive the converter to its limits. Increasing gain can help the first and distort the second. The right setting can change as an aircraft passes, and the two channels can need quite different settings. A quiet sky alone tells us little about gain.

**Manual.** Set a fixed tuner gain. This is the easiest way to compare two antennas or measure a change to the front end. In RF analysis, switching directly from Airscribe AGC to Manual captures the current gain step. Watch the mean level, peak trace, clip fraction and valid message rate together.

**RTL AGC.** The tuner controls its gain internally. Airscribe uses the tuner gain mode in [librtlsdr](https://github.com/osmocom/rtl-sdr/blob/master/include/rtl-sdr.h) and leaves the RTL2832 digital AGC alone. The app does not know the instantaneous analog gain in this mode. A preamplified installation can show a dramatically higher noise floor and persistent clipping. Once the ADC has saturated, scaling the resulting samples down cannot restore the missing pulse shape.

**Airscribe AGC.** The default is a slow software controller per channel. It changes analog tuner gain through the manual interface. The 1090ES path starts at 20.7 dB and the UAT path at 28.0 dB. After tuning, the controller skips eight measurement windows for settling. Each subsequent window covers about 32 ms of samples.

| Evidence within a group of 64 windows | Response |
| --- | --- |
| At least 3 windows with 0.05% or more clipped sample pairs | Step down as soon as the third qualifies |
| At least 16 windows with mean power above −22 dBFS | Step down as soon as the sixteenth qualifies |
| At least 56 windows below −30 dBFS and none reaching the clipping threshold | Step up at the end of the group |
| Anything else | Hold gain |

An adjustment starts a new settling period. The gap between the thresholds keeps the gain from reversing direction in response to small fluctuations. These thresholds are initial engineering choices in [gain.rs](../src/gain.rs). They measure total input power and clipping. A sustained interferer can therefore reduce the gain even if there are no aircraft. Airscribe never uses a lack of decoded messages as a reason to increase gain.

**Try it.** Open RF analysis with live reception running. Observe one channel for a minute on Airscribe AGC. Freeze it with Manual and reduce gain by one step. Which trace moves first? Compare the noise floor, clipped fraction and message rate. Try RTL AGC briefly and switch back if clipping rises. Repeat under similar traffic conditions. Two short packet counts from different times cannot establish which mode is more sensitive.

## Tuning, sampling and aliasing

Multiplying a radio signal by a local oscillator creates sum and difference components. Filtering and quadrature conversion give two streams separated by a quarter cycle. Together I and Q let the receiver distinguish a tone above the tuned frequency from one below. Under the convention used here, a positive offset rotates counterclockwise in the complex plane.

At complex sample rate Fs, one unambiguous frequency interval is −Fs/2 to +Fs/2, with the upper boundary excluded. At 2 MS/s, a +1.2 MHz offset that leaks through the analog filtering appears at −0.8 MHz. The sampled rotations differ by exactly one whole turn per sample. No FFT can separate two tones that have already aliased to the same sequence.

**Try the frequency wheel.** Change the offset across a Nyquist boundary. Follow consecutive samples in order. At exactly one turn per sample, a rotating input appears stationary.

![Complex samples at two offsets separated by one sample rate](figures/alias.svg)

A tuner error of 1 part per million at 1090 MHz corresponds to 1090 Hz. Frequency correction in **ppm** is unrelated to **PPM**, the pulse-position modulation used by 1090ES. The signal path also has finite bandwidth, so the usable passband can be narrower than the mathematical sample interval.

## From USB bytes to a burst

A 32,768-byte input block holds 16,384 pairs. At 2 MS/s it lasts 8.192 ms. A 120 µs message can straddle the boundary between two blocks. An independent search in each block would lose it.

Airscribe converts consecutive unsigned bytes into a complex sample by subtracting 127.5 from each component and dividing by 128. The zero level lies halfway between two codes. This is a fixed normalization. A persistent DC offset in the receiver can still produce a line at the center of the spectrum.

The detector saves the last 239 samples of a 1090 block. With the next sample it can test the first previously incomplete 240-sample window. The UAT path keeps 8,903 samples because the longest supported candidate is a ground uplink. This lookahead adds latency even for a short UAT report.

Each USB owner hands numbered blocks to a DSP worker over an eight-block bounded queue. If the queue fills, acquisition counts a drop. At a gap the detector discards its unfinished tail. Joining unrelated halves would invent a waveform. The display has separate bounded history. A missed display update, a queue overrun and a rejected packet describe three different events. Zero reported drops cannot rule out every driver or hardware loss.

See the implementation in [engine.rs](../src/engine.rs) and [dsp.rs](../src/dsp.rs).

## How to read the spectrum

A length-N discrete Fourier transform compares a finite sample block with N rotating references. A tone completing an integer number of cycles in the block aligns with a frequency bin. Other frequencies distribute energy across bins. Applying a Hann window reduces distant leakage at the price of a wider main lobe. It cannot create extra observation time.

Airscribe uses non-overlapping 512-sample blocks and centers zero frequency. The periodic window is scaled to sum to one. A complex tone of magnitude 0.5 exactly on a bin gives a peak of 0.25 in power or −6.02 dBFS. The FFT unit test checks this example.

| Quantity | 1090ES | UAT |
| --- | --- | --- |
| Sample rate | 2.000 MS/s | 2.083333 MS/s |
| Time per FFT | 256 µs | 245.76 µs |
| Bin spacing Fs / N | 3906.25 Hz | 4069.01 Hz |
| Hann noise bandwidth | 5859.38 Hz | 6103.51 Hz |
| Subtract for dBFS/Hz | 37.68 dB | 37.86 dB |

For white noise, the effective noise bandwidth is Fs times the sum of squared window coefficients divided by the square of their sum. For a periodic Hann that is 1.5 bins. Subtract 10 log₁₀ of this bandwidth in Hz from the bin reading to estimate spectral density. The floor and top controls use bin units. The cursor and vertical labels follow the unit switch.

**Why does a burst disappear?** Imagine a constant-envelope burst with 120 µs of energy in an otherwise silent 32 ms interval. Its time-averaged power is smaller than its on-state power by roughly 24.3 dB. A real PPM burst also has gaps and distributes energy across frequencies. The peak trace and time-domain detector answer questions the mean cannot.

For the window and density derivation see [Heinzel, Rüdiger and Schilling on spectrum estimation](https://dcc.ligo.org/public/0111/T1400010/001/FFTanalysis.pdf).

## Five views of the same samples

| View | What Airscribe accumulates | A useful question |
| --- | --- | --- |
| Mean | Linear FFT power averaged per update, then smoothed in dB | Where is the persistent noise floor? |
| Peak | Per-bin maximum with a falling trace | Did a brief burst reach this frequency? |
| Phosphor | Decaying counts in 1 dB cells | How often does this bin visit a level? |
| Waterfall | Time rows blending 62% mean and 38% peak in dB | When did the pattern change? |
| Packet Lab | A verified burst with its I/Q samples and decisions | What produced this bit? |

The 40 dB decay control sets the time for an isolated peak to fall by 40 dB. Phosphor counts decay exponentially on a related time scale. Waterfall contrast remaps color. A bright pixel in that blended waterfall is not a calibrated spectral-density estimate.

The input level is computed over a processing interval. Packet level instead averages power over the captured burst. A large difference between them is expected for sparse transmissions. Clipping counts sample pairs where either component reaches a converter rail. Interference can overload an analog stage before this indicator moves.

**A diagnostic sequence.** First check the sample rate and queue drops. Then compare the noise floor, clipped fraction and peak activity. Look at candidates and verified messages separately. A 1090 candidate has passed a preamble and format screen. A UAT candidate has passed a sync comparison. Dividing verified counts by candidate counts across these two different tests does not measure relative receiver sensitivity.

Continue with the [four practical experiments](teaching.md).
