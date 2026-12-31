# Airscribe Field Guide

What has to happen between a pulse arriving at an antenna and a track appearing on a map? Start with the aircraft, or pick up the trail at a receiver.

| Chapter | Question to investigate |
| --- | --- |
| [01 · Radios aboard an aircraft](aircraft.md) | Which antennas transmit, which listen, and which do both? |
| [02 · The 1090ES physical layer](1090es.md) | How can the first eight bits identify a message format? |
| [03 · Inside a UAT burst](uat.md) | How do you recover a bit when both symbols have the same amplitude? |
| [04 · Building the receiver](receiver.md) | Which changes to a spectrum plot can affect the number of decoded messages? |
| [05 · From antenna to aircraft](teaching.md) | Can you predict what the decoder will do before you change a signal? |

**First visit.** Read [One service, two data links](aircraft.md#one-service-two-data-links). Open the 1090ES chapter and predict what happens when you change the last bit of the first byte. Then repeat the experiment on a received frame in Packet lab. Why does the downlink format stay the same while the integrity check changes?

## Using the guide in Airscribe

Run `cargo run --release -- --simulation` for two repeatable simulated channels without hardware. Add `--1090` or `--978` to study one link at a time. The [receiver setup](../README.md#run) explains live reception with one or two radios. All experiments are receive-only.

Open **Field guide**. Search filters sections by heading and body text. Select a chapter to expand its sections. Use **A−** and **A+** to adjust text size. **Pop out** keeps the guide beside the receiver while you work. **Dock guide** returns it to the main window.

* Select an antenna number in the aircraft drawing. On the spectrum tour choose **950–1250** to separate the surveillance links and ranging channels.
* In the 1090ES chapter click any data bit. In the UAT chapter change carrier error. In the receiver chapter try a tone offset of +2 MHz. The diagrams are ideal models with independent controls.
* In the 1090ES and UAT chapters, **Packet lab** holds a matching frame from the current source. It prefers the current packet, then looks for the newest match in the log. If no frame is available, the guide shows whether the receiver is waiting, stopped or the link is disabled. **Resume** releases the held frame. This action uses received data independently of the diagram settings.

![Field guide showing the interactive antenna atlas](field-guide.png)

The chapters and figures are embedded in the executable. External references open in a browser.

The guide describes civilian systems, with US examples and selected international differences. Equipment varies by aircraft, operator, mission and region. Use this as a learning resource, never for navigation, separation, installation or flight procedures.
