# From antenna to aircraft

Run `cargo run --release -- --simulation`. All four experiments work offline. The simulator constructs messages, adds parity, modulates them and adds noise. It feeds the same DSP used with live radios. It simplifies timing and propagation, so expect cleaner waveforms than on the air.

## 1. Where does one bit live?

Open **Packet lab**, filter **1090ES**, and select a packet. Start at **Byte 000**. The list stays still while you point at it. Sampling continues.

1. Select **Preamble**. Find four pulses in the magnitude plot. At two million samples per second, a sample lasts 0.5 µs. The pulse indices 0, 2, 7 and 9 give the times 0, 1, 3.5 and 4.5 µs.
2. Return to the first byte by clicking **Preamble** again. Each column contains two complex samples. For each sample, the receiver calculates the envelope as `sqrt(I² + Q²)`. A stronger first half gives 1. A stronger second half gives 0.
3. Read the eight decisions left to right. Simulated DF17 frames begin with `10001101`, or `8D`. The first five bits are `10001`, decimal 17. Click **Downlink format** in the field table to locate just those bits.

**Check your prediction.** A 112-bit message takes 112 µs. Including the preamble, it uses 240 complex samples, or 480 unsigned bytes from the dongle. Byte numbers start at zero. Protocol bit numbers start at one, after the preamble.

## 2. What if amplitude carries almost no information?

Filter **UAT** and choose a long UAT packet. Compare its I (lemon-yellow circles) and Q (rose-pink squares) traces with the 1090 MHz example. Select **Sync word** to see how the burst begins, then return to the first data byte.

* A complex sample is a point in the I/Q plane. Multiplying the second sample by the conjugate of the first gives a vector whose angle is the change in phase.
* The receiver estimates a threshold from the known ones and zeros of the sync word. A phase change above the silver threshold line gives a one. At 2.083333 MS/s, each two-sample decision spans about 0.96 µs.
* Select **Altitude**. The solid blue byte (010) holds the first eight bits of the 12-bit code. The tinted byte (011) holds the remaining four. Click **>** and look at the sample plot. Only the first four columns belong to altitude. The next four describe navigation integrity (NIC).
* Read the full code in the decoded fields. For example, a code of 217 gives `(217 − 41) × 25 = 4400 ft`. Zero indicates missing altitude.

**Check your prediction.** The 36 sync bits, 34 data bytes and 14 parity bytes give `2 × (36 + 48 × 8) = 840` complex samples.

## 3. Detect an error, then repair one

Choose a 1090ES packet. Click one bit and watch the CRC remainder. **Restore** returns it to zero. Repeat with a UAT packet that initially reports zero corrections. One altered bit changes one Reed–Solomon symbol, which is one byte. The decoder can correct up to six erroneous bytes in a basic downlink and seven in a long downlink under the hard-decision model used here.

The hex grid shows received bytes in wire order, including parity. The field table uses the original verified payload after error correction. The experiment works on a separate copy. On an uplink, six interleaved codewords complicate the mapping. Clicking a field locates the corresponding wire byte.

**Try a second comparison.** Choose a 1090ES airborne position report. The two CPR fractions each describe a location within a repeating grid. The tracker needs an even and odd report from the same aircraft within 10 seconds to resolve a global position. A UAT state vector carries its own absolute position. Notice how a callsign can appear before a map marker.

**What do the range rings measure?** In Overview, open **Map…**, choose **Place or address**, enter `KBNA` and select Nashville International. Apply the airport view to see the runways. Then switch the radius to **Local** and find a track. Drag the map by one ring. The track's distance from the crosshair changes because the rings measure distance from the map center. For a live receiver, use **Lat / lon** to place the crosshair at the antenna. **Auto** uses the first aircraft position of the live session.

## 4. Separate display settings from receiver settings

In **RF analysis**, change one setting at a time and record the receive rate, clip percentage and valid messages per second.

| Change | What to look for |
| --- | --- |
| Increase simulated attenuation in 5 dB steps | Bursts approach the noise floor. Valid messages eventually become scarce. Compare the two bands. |
| Return attenuation to zero and increase noise | The floor rises. Some bursts still stand out on the peak trace. |
| Toggle phosphor or change the 40 dB decay time | The display retains a different history. The decoder sees the same samples. |
| Switch from dBFS/bin to dBFS/Hz | The vertical labels change. At 2 MS/s the Hann noise bandwidth is `1.5 × 2000000 / 512 = 5859.375 Hz`. Subtract about 37.68 dB to express the same estimate per Hz. |
| In live mode, choose Manual and increase tuner gain gradually | Watch both clipping and valid packets. Loud nearby signals can saturate an amplified front end. |

The bright line represents a smoothed mean of window powers. The thin line is a decaying peak. Phosphor brightness reflects how often FFT power visits a level at a frequency. Waterfall intensity blends mean and peak levels in dB to expose brief bursts. The calibrated readout is on the spectrum cursor. dBFS describes digital full scale and does not provide antenna power in dBm.

For the last experiment, restore attenuation to 0 dB and noise to 1× on both channels. **Reset** in Spectrum controls resets the display settings only.
