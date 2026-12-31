# Airscribe Field Guide

What has to happen between a pulse arriving at an antenna and a track appearing on a map? Start with the aircraft, or pick up the trail at a receiver.

| Chapter | Question to investigate |
| --- | --- |
| [01 · Radios aboard an aircraft](aircraft.md) | Which antennas transmit, which listen, and which do both? |
| [02 · The 1090ES physical layer](1090es.md) | How can the first eight bits identify a message format? |
| [03 · Inside a UAT burst](uat.md) | How do you recover a bit when both symbols have the same amplitude? |
| [04 · Building the receiver](receiver.md) | Which changes to a spectrum plot can affect the number of decoded messages? |
| [05 · From antenna to aircraft](teaching.md) | Can you predict what the decoder will do before you change a signal? |

The diagrams here show worked examples. Run `cargo run --release` for two repeatable simulated channels without hardware. The [receiver setup](../README.md#run) explains live reception. All experiments are receive-only.

The guide describes civilian systems, with US examples and selected international differences. Equipment varies by aircraft, operator, mission and region. Use this as a learning resource, never for navigation, separation, installation or flight procedures.
