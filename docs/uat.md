# Inside a UAT burst

Imagine rotating a pencil steadily clockwise or counterclockwise without changing its length. A detector measuring only length cannot tell the two movements apart. At 978 MHz, a Universal Access Transceiver (UAT) receiver needs the direction of phase rotation. Its continuous-phase frequency-shift keying (CPFSK) lets the carrier change instantaneous frequency without a phase jump at a bit boundary.

![Phase changes for the two symbols at two samples per bit](figures/phase.svg)

At the nominal bit rate of 25/24 Mbit/s, a bit lasts 0.96 µs. A one raises the instantaneous frequency by nominally 312.5 kHz, a zero lowers it by the same amount. The tone separation is 625 kHz. The modulation index is the separation divided by the bit rate, **0.6**.

At two complex samples per bit, the sample interval is about 0.48 µs. An ideal frequency displacement of 312.5 kHz rotates the sample by 2π × 312500 × 0.00000048 = **0.9425 rad**, or 54°, between samples. The rotation across a complete bit is twice that. Confusing the two intervals gives a factor-of-two error.

## Finding phase and timing

Let z₀ and z₁ be adjacent complex samples. Conjugating z₀ reverses its angle. Multiplication by z₁ then subtracts the original angle from the new one. A phase angle common to both samples cancels.

```text
real = I₀ I₁ + Q₀ Q₁
imag = I₀ Q₁ − Q₀ I₁
Δφ = atan2(imag, real)
```

For z₀ = 1 + j0 and z₁ ≈ 0.588 + j0.809 the result is about +54°. Reverse the sign of Q₁ and the result becomes −54°. A positive frequency error adds a common rotation to both ideal decisions. A 20 kHz error contributes about 0.060 rad per sample. This is one reason to estimate the decision threshold from a known sequence.

The two 36-bit synchronization words are complements. Written with the first transmitted bit on the left, the downlink word is **EACDDA4E2** and the ground uplink word is **153225B1D**. Airscribe tries both sample-pair alignments. It uses the sign of the imaginary term for a fast first comparison with each sync pattern. The Sync bit errors control sets the allowed number of mismatched bits at this stage.

For a candidate, the receiver averages phase changes separately for the known ones and zeros. The midpoint becomes the threshold for the rest of the burst. A large offset can prevent this second stage from ever starting. Raising sync tolerance can increase false candidates. It does not increase the error-correcting capacity of the message.

The ICAO UAT signal specification (ACP-WGW01/WP07, UAT SARPs) describes synchronization and modulation. [FlightAware dump978](https://github.com/flightaware/dump978) provides an independent receiver implementation.

## Three frame layouts

The link uses a one-second time structure with a ground uplink segment followed by an ADS-B segment. An individual transmission occupies only part of this interval. Ground stations can send information to aircraft. Aircraft broadcasts and ground-originated traffic reports can share the traffic message format.

| Format | Data + parity bytes | Active bits with sync | At 2 samples/bit |
| --- | --- | --- | --- |
| Basic | 18 + 12 | 276 | 552 |
| Long | 34 + 14 | 420 | 840 |
| Ground uplink | 432 + 120 | 4452 | 8904 |

Multiply the active bit counts by 0.96 µs to obtain 264.96, 403.20 and 4273.92 µs respectively. These intervals exclude RF ramp and guard time. The first displayed hex byte comes after the sync word.

The first five data bits of an aircraft message carry a payload type code. Type zero denotes a basic message. A long message has additional fields whose meaning depends on type. If the type bits themselves are damaged, using them to choose a decoder too early could lose a recoverable frame. Airscribe tries the long code and then the short code, checking length consistency after correction.

A ground uplink carries six logical blocks. Each has 72 data bytes and 20 parity bytes. The first six on-air bytes after sync are byte zero of blocks zero through five. Wire byte 6 is byte one of block zero. To reconstruct block b, read wire positions b, b+6, b+12 and so on. Repair each block before concatenating its data. An eight-byte station header then precedes 424 bytes of application space.

## What error correction buys

Reed–Solomon coding here works on eight-bit symbols. RS(30,18) means 18 data symbols in a 30-symbol codeword. With unknown error locations and no erasures, the correction radius is half the parity count, rounded down. The three cases are six erroneous bytes, seven erroneous bytes and ten erroneous bytes per uplink block.

**Predict first.** Eight bad bits within a single byte cost one symbol. Eight isolated bit errors in eight different bytes exceed the guaranteed radius of even the long downlink. Sixty consecutive corrupted wire bytes in an otherwise clean ground uplink distribute ten errors into each of the six blocks. This explains the value of interleaving when interference arrives in bursts.

Airscribe computes syndrome values to test the codeword. If needed, it uses Berlekamp–Massey to find an error locator polynomial, searches the transmitted positions, solves for the byte corrections and checks the syndromes again. A valid codeword can still be wrong if the corruption was severe. Treat a reported correction count as the changes made by this decoder.

In Packet Lab the byte grid retains the received order, including parity. Decoded fields come from corrected data. Select a bit to try a change in a copy. The simulation deliberately corrupts a byte in every seventh UAT burst so that you can also find frames that arrived needing repair.

## Read a state vector

Use this 18-byte payload from the receiver tests. Sync and parity have already been removed. Read each field most significant bit first. Longitude begins in the final bit of the seventh byte, so crossing a byte boundary correctly matters.

```text
00 A6 6E F1 35 44 5D 52 5A 0C 05 19 11 90 21 20 48 00
```

| Bits | Field | Example |
| --- | --- | --- |
| 1–5 | Payload type | 0, basic |
| 6–8 | Address qualifier | 0, ICAO address via ADS-B |
| 9–32 | Address | A66EF1 |
| 33–55 | Latitude | 1745454 |
| 56–79 | Longitude | 11087110 |
| 80 | Altitude source | 0, barometric |
| 81–92 | Altitude code | 81 |
| 93–96 | Navigation integrity category | 9 |
| 97–98 | Air or ground state | 0, airborne subsonic |

Multiply both angle codes by 360 / 16777216. Wrap latitudes above 90° by subtracting 180° and longitudes above 180° by subtracting 360°. This gives **37.45338° N, 122.09643° W** from one report. The altitude is (81 − 41) × 25 = **1000 ft**. Zero altitude code means unavailable. Integrity is a separate indication from coordinate resolution.

For airborne reports, the north and east components use sign and magnitude fields. Remove the one-count offset and apply the speed scale before computing track. The ground layout instead carries a speed and direction-type indicator. Payloads 1 and 3 can carry a mode-status block. Its three base-40 words pack an emitter category and eight characters. A flag distinguishes a callsign from a flight-plan identifier.

The address qualifier matters when distinguishing direct traffic, alternative addresses and rebroadcast targets. Airscribe displays the qualifier but currently groups reports by link and address alone. See ICAO Doc 9861, Manual on the Universal Access Transceiver, for the payload layouts. Compare the [dump978 field decoder](https://github.com/mutability/dump978/blob/master/uat_decode.c) with [Airscribe’s decoder](../src/decode.rs).

## Traffic and weather from the ground

A UAT receiver can hear traffic without hearing a ground station. A ground uplink is a distinct kind of transmission. Its header includes station position and validity, timing information, application-data validity, slot and site fields. Within the application area a two-byte information-frame header contains a nine-bit length and a four-bit type, with reserved bits between. Length counts the following data bytes.

Flight Information Service–Broadcast (FIS-B) is a US ground broadcast service for products such as radar mosaics, weather observations and aeronautical notices. Decoding one uplink does not necessarily yield a whole product. Product identification, time interpretation, segment assembly and content decoding are additional steps. Airscribe currently reports the header and counts bounded information frames. It does not display decoded weather products.

A quiet UAT plot is a useful diagnostic exercise. Check sample throughput, assigned filter path, gain and noise before counting candidates. Ground coverage depends on geometry, and many aircraft use 1090ES. A zero valid-message count alone cannot distinguish a quiet channel from a receiver fault. Switch to simulation to study a known waveform without relying on local traffic.

See the [FAA guide to ADS-B In services](https://www.faa.gov/air_traffic/technology/adsb/pilot) for the difference between ADS-R, TIS-B and FIS-B.
