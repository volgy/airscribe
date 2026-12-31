# Radios aboard an aircraft

An airliner approaching a runway can listen to a localizer, ask a ground beacon for its distance, measure the height of its own belly above the terrain, and announce its position to anyone listening. These four jobs require four different answers to a simple question. **Who supplied the radio energy that reached the receiver?**

![Aircraft antenna atlas with eight numbered locations](figures/antennas.svg)

Read the installation from nose to tail. The drawing combines representative installations. A radome is a protective cover transparent to the intended radio waves. One cover can hide several antennas, and a flush antenna can be hard to see.

| Point | Typical installation | What the placement tells you |
| --- | --- | --- |
| 1 | Weather radar behind the nose | A steerable beam scans the volume ahead. |
| 2 | GNSS patch on the crown | A broad upward view helps it see several satellites at once. |
| 3 | VHF blade above the fuselage | A roughly vertical element favors coverage around the aircraft. Another blade below can reduce airframe shadowing. |
| 4 | Satellite terminal under a dorsal radome | A directional antenna tracks a satellite as the airplane turns. |
| 5 | HF coupler and element in the tail | The airframe can form part of an electrically long antenna system. |
| 6 | Upper and lower surveillance antennas | A transponder can use diversity. A separate TCAS antenna array can estimate bearing. |
| 7 | Radio altimeter pair on the belly | Separate transmit and receive apertures look down at the reflecting surface. |
| 8 | DME blade on the underside | The aircraft exchanges pulse pairs with a ground station. |

On a small airplane the weather radar and satellite terminal may be absent. Look instead for a VHF whip, a GNSS puck, a transponder antenna and a V-shaped navigation antenna. A glider might add a FLARM antenna. A helicopter may carry radar height sensing and a rescue direction finder. Equipment fit is more informative than silhouette.

## A spectrum tour

![Civil aviation spectrum from beacons to satellite broadband](figures/spectrum.svg)

Read left to right in factors of ten. At 120 MHz a free-space quarter wavelength is about 62 cm. At 1090 MHz it is about 6.9 cm. Divide 299.8 by the frequency in MHz to get wavelength in metres, then divide by four. Loading, the radome, the aircraft skin and the desired pattern all affect the final antenna dimensions.

The table uses MHz throughout. These are selected operating regions or example carriers, with direction relative to the aircraft. Shared bands contain many channels and users. A range does not describe the occupied bandwidth of a single transmitter.

| System | MHz | Airborne role | Signal or observable |
| --- | --- | --- | --- |
| NDB / ADF | 0.190–0.535 | Receive | Bearing to a beacon, typical US range of frequencies |
| HF | 2.85–22 | Both | Selected channels for oceanic voice and data |
| Marker beacon | 75 | Receive | Passage through a narrow upward beam |
| VOR / localizer | 108–117.975 | Receive | Bearing or runway alignment |
| VHF COM | 117.975–137 | Both | Voice, calling tones and digital links |
| Glide slope | 329.15–335 | Receive | Vertical guidance |
| ELT | 406–406.1 | Transmit | Coded distress bursts |
| FLARM | 868 | Both | European example, regional variants |
| DME | 960–1215 | Both | Paired ranging channels |
| UAT | 978 | Both | Surveillance and ground information |
| Interrogations | 1030 | Both | Received by transponder, sent by active TCAS |
| Replies and ES | 1090 | Both | Transponder transmissions and traffic reception |
| GPS L5 | 1176.45 | Receive | Code and carrier ranging |
| GPS L2 | 1227.60 | Receive | Additional ranging frequency |
| GPS L1 | 1575.42 | Receive | Satellite navigation and augmentation |
| L-band SATCOM | 1525–1660.5 | Both | Selected mobile satellite sub-bands |
| Radio altimeter | 4200–4400 | Both | Terrain echo |
| MLS | 5031–5090.7 | Receive | Scanning approach beams |
| AeroMACS | 5091–5150 | Both | Airport surface broadband |
| Weather radar | 9300–9500 | Both | Typical X-band precipitation echoes |
| Ku SATCOM | 14000–14500 | Transmit | Example broadband return link |
| Ka SATCOM | 29500–30000 | Transmit | Example broadband return link |

Notice the overlap near 1 GHz. DME, UAT and the surveillance pair have to coexist. A receiver can hear strong pulses from a neighboring service even when its decoder never produces a single message from that service.

Band references include the [ICAO spectrum handbook, volume I](https://www.icao.int/sites/default/files/FSMP/Doc.9718-Vol-I-AdvanceUneditedVersion-2021.pdf), [ICAO frequency planning handbook](https://www.icao.int/sites/default/files/FSMP/Doc.9718-Vol-II-2nd-Edition-2022_corr000.pdf) and [FAA navigation aids](https://www.faa.gov/air_traffic/publications/atpubs/aim_html/chap1_section_1.html).

## Voice and operational data

**VHF voice.** Air traffic control, airline operations and pilots share channels by taking turns. The usual civil voice signal has a carrier and two amplitude-modulated sidebands. A push-to-talk exchange appears as a central line with speech energy on both sides. Channel spacing, commonly 25 kHz or 8.33 kHz depending on region, describes the frequency plan. It does not tell you how wide the voice spectrum is. Line of sight explains why a ground listener often hears the airplane much farther away than the controller at the other end.

**HF voice and HFDL.** Beyond VHF coverage, an HF signal can return from the ionosphere. The useful channel changes with path, time and solar conditions. Upper sideband voice suppresses the carrier and one sideband. The receiver reconstructs the missing reference. HF Data Link uses digital bursts. SELCAL sends a sequence of tone pairs to alert a particular crew on a monitored voice channel. It does not require its own RF band.

**ACARS, VDL and CPDLC.** A maintenance report and a controller clearance may share a bearer while serving different users. Classic VHF ACARS uses 2400 bit/s audio minimum-shift keying over an AM channel. VDL Mode 2 sends differential eight-phase symbols at 10,500 symbols/s. Each symbol represents three bits, giving 31,500 raw bit/s before overhead. ACARS messages can also travel over VDL Mode 2, HFDL or satellite. Controller–pilot data link communications (CPDLC) describes a dialogue application. The selected network determines how its messages travel.

**SATCOM.** Flight-deck voice and data can pass through a mobile satellite service in L band. A high-gain terminal needs to maintain pointing through roll and pitch. A low-gain antenna trades link margin for wider angular coverage. Geostationary and low-orbit systems differ in propagation delay, apparent satellite motion and handover rate. ADS-C, used for surveillance over data links, reports under an agreed contract to a particular service provider. ADS-B broadcasts without such a contract.

See [ICAO's VHF data link overview](https://www.icao.int/sites/default/files/APAC/Meetings/2024/2024%20Frequency%20Use%20Seminar/5-Presentations/SP12_ICAO-APAC-Data-Link-in-Europe.pdf) and the [FAA Aeronautical Information Manual](https://www.faa.gov/air_traffic/publications/atpubs/aim_html/).

## Navigation by angle and time

**Direction finding.** A non-directional beacon (NDB) transmits an identifiable carrier. The airborne automatic direction finder (ADF) compares responses of a directional loop and a sense antenna to resolve bearing ambiguity. Lightning and nighttime propagation can distort a bearing. A VHF omnidirectional range (VOR) station instead supplies two 30 Hz components. Their phase difference encodes a radial from the station. Conventional and Doppler VOR create the signals differently while serving the same airborne indication.

**Approach beams.** The ILS localizer occupies assigned channels in the lower part of the VHF navigation band, interleaved with VOR. A paired UHF glide slope provides elevation. A receiver compares depths of 90 Hz and 150 Hz modulation. Equal depths identify a guidance surface. This is an angular measurement. Older 75 MHz marker beacons indicate passage over particular points. Microwave landing system (MLS) equipment derives angles from the timing of sweeping microwave beams. Deployment is limited.

**Distance measuring equipment.** The airplane interrogates a DME station with pairs of pulses. The station answers on a paired channel 63 MHz away. The aircraft recognizes replies corresponding to its own irregular interrogation times among replies to many aircraft. Remove the prescribed station delay, multiply the remaining round-trip time by the speed of light, then divide by two. A residual 123.5 µs gives about 10 nautical miles of slant range. Directly above the station, height alone can explain a substantial reading.

**Satellite ranging.** GPS, Galileo, GLONASS and BeiDou are constellations. A GNSS antenna receives overlapping signals from many spacecraft. A receiver aligns a local ranging code with each satellite and estimates delay. The receiver clock adds a shared unknown to the ranges. A basic three-dimensional solution therefore needs at least four independent measurements. Which signals enter the solution depends on the installed receiver. The spectrum chart shows GPS L1, L2 and L5 as examples.

**Augmentation.** A satellite-based augmentation system such as WAAS broadcasts corrections and integrity information over a satellite path. A ground-based augmentation system (GBAS) sends local information via VHF data broadcast. The aircraft combines that information with its own observations. An antenna receiving GNSS does not broadcast the airplane's position back to the GNSS satellites.

Sources include the [FAA navigation chapter](https://www.faa.gov/air_traffic/publications/atpubs/aim_html/chap1_section_1.html) and [GPS interface specification](https://archive.gps.gov/technical/icwg/IS-GPS-800E.pdf).

## Surveillance and collision avoidance

**Echo, reply, broadcast.** Primary radar listens for the echo of its own pulse. A primary surveillance target needs no onboard radio. Secondary surveillance radar asks a question at 1030 MHz and listens for a reply at 1090 MHz. A transponder in Mode A reports a four-digit octal code. Mode C supplies pressure altitude. Mode S allows selective interrogation using a 24-bit address and supports additional data exchanges.

An extended squitter is a transmission that needs no interrogation. ADS-B Out sends information derived from onboard sensors. ADS-B In receives traffic and, in suitable systems, other services. A 1090 MHz receiver can hear both replies and extended squitters. Airscribe checks only a subset. Its [1090ES decoder](1090es.md) and [UAT decoder](uat.md) reach similar aircraft state estimates through quite different waveforms.

**Who measured the position?** A ground network performing multilateration compares the times at which several synchronized receivers observed the same transmission. The aircraft need not include its coordinates. A space-based ADS-B receiver instead listens for an aircraft's own 1090ES report from orbit. Neither requires a special multilateration or space-based antenna on the transmitting aircraft.

**Who sent this report?** In the US, ADS-B Rebroadcast (ADS-R) relays reports between links. Traffic Information Service–Broadcast (TIS-B) can send ground-surveillance tracks to aircraft. One aircraft may therefore be represented by multiple received reports. A 24-bit identifier, a callsign and the four octal digits of a squawk answer different questions. Airscribe tracks by link and address. It does not fuse these reports into a guaranteed count of distinct aircraft.

**Collision avoidance.** ACAS describes a family of airborne collision avoidance systems. TCAS II can interrogate nearby transponders, measure range and bearing, and use altitude reports to assess encounters. An upper directional array and a lower antenna help maintain coverage as relative geometry changes. Hybrid surveillance can use ADS-B to reduce interrogations. FLARM, common in gliding, exchanges position and predicted movement using a separate regional radio system. Around 868 MHz in Europe and 915 MHz in North America are representative examples.

See the [EUROCONTROL ACAS guide](https://www.eurocontrol.int/sites/default/files/2025-09/eurocontrol-safety-acas-guide-5-0.pdf), [FAA ADS-B In services](https://www.faa.gov/air_traffic/technology/adsb/pilot) and [PowerFLARM installation manual](https://www.flarm.com/wp-content/uploads/2024/03/FTD-077-PowerFLARM-Fusion-Installation-Manual.pdf).

## One service, two data links

**Automatic Dependent Surveillance–Broadcast** explains what the aircraft is doing. Automatic means the avionics send reports without a pilot keying a microphone or a radar asking a question. Dependent means the reports depend on onboard position and other data sources. Surveillance is the use of those reports to follow traffic. Broadcast means many receivers can listen to the same transmission.

In the United States two radio links can carry ADS-B. The message formats and even the physical quantities that reveal the bits are different. Start with a single position report and compare the two paths through Airscribe.

| Question | 1090ES | UAT |
| --- | --- | --- |
| What does the name mean? | 1090 MHz Extended Squitter | Universal Access Transceiver |
| Where is the carrier? | 1090 MHz | 978 MHz |
| What reveals the bit? | Time of a pulse in a 1 µs interval | Direction of phase rotation in a 0.96 µs interval |
| How does the burst start? | Four pulses in 8 µs | A 36-bit synchronization word |
| How much traffic data? | 112 bits including parity for an extended squitter | 18 or 34 data bytes plus parity |
| What happens to a damaged report? | Airscribe rejects a nonzero CRC | Reed–Solomon can repair some byte errors |
| What puts a marker on the map? | A recent pair of compatible airborne position reports | One usable absolute position |

**Try a prediction.** Both aircraft have just appeared in the table. One is still missing from the map. What would you look for in the packet log? Check which link supplied the track. An identification message can supply a callsign without a position. A perfectly decoded airborne position on 1090ES can still be waiting for its partner.

Follow [a pulse into a position report](1090es.md) or [a phase change into a UAT state vector](uat.md). For service terminology see the [FAA surveillance systems chapter](https://www.faa.gov/air_traffic/publications/aim_html/chap4_section_5.html).

## Measuring the world with echoes

**Weather radar.** A nose-mounted antenna sweeps a narrow beam. Delay places a return in a range cell. Received power depends on precipitation, range, antenna gain and attenuation along the path. Heavy rain can hide a second cell behind it. A dark region beyond a bright echo is therefore ambiguous. Doppler processing can also estimate radial motion for turbulence or predictive windshear functions. Some larger aircraft use other bands. The X-band example in the chart is common.

**Radio height.** A frequency-modulated continuous-wave radio altimeter sweeps frequency and compares its current transmission to a delayed echo. On an ideal linear ramp with slope S in Hz/s, delay τ produces a beat frequency near Sτ. The inferred height is approximately cτ/2 for a vertical path. As a thought experiment, at 100 m above level ground the round trip takes about 0.67 µs. The instrument responds to reflecting terrain or structures below the airplane. A pressure altimeter and a satellite height solution have different references.

**Other echo sensors.** Some specialized aircraft use oblique Doppler beams to measure velocity over the ground. Others carry scanning or imaging radars for surveying, search or maritime work. The antenna geometry and mission matter more than the name of the band. A highly directional airborne radar can be hard to observe from the ground even at short range.

Consult [ICAO's spectrum handbook](https://www.icao.int/sites/default/files/FSMP/Doc.9718-Vol-I-AdvanceUneditedVersion-2021.pdf) for the aeronautical radionavigation bands and the [FAA antenna installation guidance](https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC%2043.13-2B.pdf) for airframe effects.

## Distress, cabin and airport links

**Emergency beacons.** An emergency locator transmitter (ELT) can send a coded 406 MHz distress burst to the Cospas-Sarsat system. A beacon can include position if it has a suitable source. A lower-power 121.5 MHz homing signal helps rescuers close the final distance. That frequency also serves as a voice emergency channel. Treat distress transmissions as real events. Use simulation for demonstrations.

**Cabin and backhaul.** A passenger's Wi-Fi radio talks to a local access point, commonly at 2.4 or 5 GHz. Bluetooth devices share the 2.4 GHz region. Neither signal has to reach a satellite. The onboard network reaches the ground over a separate backhaul, which may be a belly antenna talking to terrestrial sites or a satellite terminal using Ku or Ka band. Ku systems often receive near 11–12 GHz and transmit near 14 GHz. Ka systems may receive near 20 GHz and transmit near 30 GHz. The exact sub-bands depend on the network.

**Airport and developing links.** Gate Wi-Fi and cellular terminals can transfer maintenance or entertainment content while parked. AeroMACS targets broadband airport surface communications in the 5 GHz region. LDACS is an evolving L-band digital air–ground system designed to coexist with incumbent users such as DME. Wireless avionics intra-communications (WAIC) concerns short onboard sensor and equipment links within the 4.2–4.4 GHz band. These examples describe very different deployment stages.

**Receiver exercise.** Pick three systems on the chart. For each one predict whether a passive observer should expect an aircraft transmission, a ground transmission or mostly silence. Then consider the two narrow SAWbird paths. Even strong local VHF speech is far outside both passbands. A missing decode can be a consequence of the antenna, filter, channel, waveform or message selection.

Further reading includes [NOAA's beacon guide](https://www.sarsat.noaa.gov/emergency-406-beacons/), [FAA Engineering Brief 97 on AeroMACS](https://www.faa.gov/sites/faa.gov/files/airports/engineering/engineering_briefs/eb-97-aeroMACS.pdf) and the [ICAO aviation spectrum strategy](https://www.icao.int/sites/default/files/FSMP/Doc9718_VolI_4th_Edition_2026_Advance_Unedited_Version.pdf).
