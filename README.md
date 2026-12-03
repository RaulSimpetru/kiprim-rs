<div align="center">

<img src="docs/logo.svg" width="88" alt="">

# kiprim

**Run a KIPRIM bench power supply from your terminal.**

[![Release](https://img.shields.io/github/v/release/RaulSimpetru/kiprim-rs?color=F5A524)](https://github.com/RaulSimpetru/kiprim-rs/releases)
[![Homebrew](https://img.shields.io/badge/brew-raulsimpetru%2Ftap%2Fkiprim-F5A524)](https://github.com/RaulSimpetru/homebrew-tap)
[![Build](https://img.shields.io/github/actions/workflow/status/RaulSimpetru/kiprim-rs/release.yml?label=build)](https://github.com/RaulSimpetru/kiprim-rs/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

One ~400 KB binary for the DC310S and DC605S over USB.<br>
Read voltage and current, set limits, switch the output and log to CSV,<br>
with guards that keep a mistyped number away from your load.

<img src="docs/demo.gif" alt="kiprim status reading a DC310S, a refused 31 V setpoint, and output on declined at the prompt" width="780">

</div>

## Install

| Platform | |
|---|---|
| macOS | `brew install raulsimpetru/tap/kiprim` |
| Linux x86_64 / ARM64 | static binary from [Releases](https://github.com/RaulSimpetru/kiprim-rs/releases), or the brew line above |
| Windows | `.zip` from [Releases](https://github.com/RaulSimpetru/kiprim-rs/releases) |
| Anywhere with Rust | `cargo install --git https://github.com/RaulSimpetru/kiprim-rs` |

No driver to install: macOS and Linux ship the CH340 driver. On Windows the
port is `COMn`; pass it with `--port` if it is not found on its own.

## Quick start

Plug in the supply and run `kiprim status`. It finds the CH340 USB bridge and
reads the model, so the guards match the hardware.

Set protection first, then the setpoints, then switch on:

```console
$ kiprim set-vlimit 5.5 && kiprim set-climit 0.6
$ kiprim set-voltage 5 && kiprim set-current 0.5
$ kiprim output on
Enable output at 5.000 V / 0.500 A? [y/N]
```

## Commands

| Command | Does |
|---|---|
| `status` | Identity, output state, setpoints, OVP/OCP, live V/I/P |
| `measure` | Live voltage, current and power |
| `set-voltage V` | Voltage setpoint, checked against the guard and read back |
| `set-current A` | Current setpoint, checked and read back |
| `set-vlimit V` | Over-voltage protection (OVP) |
| `set-climit A` | Over-current protection (OCP) |
| `output on\|off [--yes]` | Switch the output; `on` asks first unless `--yes` |
| `monitor --interval S --duration S --csv F` | Log V/I/P, optionally to a `;`-separated CSV |
| `raw "CMD"` | Send one SCPI command; queries end in `?` |

Global options: `--port` (default: the one attached CH340), `--max-voltage`,
`--max-current`. A guard can only be set lower than the model allows, never
higher.

## Safety

- **Asks before switching on.** `output on`, and any `raw` command that would
  switch the output on, ask for confirmation unless you pass `--yes`.
- **Guarded setpoints.** Values outside 0 to the guard, and anything that is
  not a number, are refused before they reach the supply.
- **Set OVP and OCP first.** The supply accepts a voltage setpoint above OVP
  and only trips once the output exceeds it. Set protection for your load
  before raising the voltage.
- **Leaves the output alone on exit.** `kiprim` never changes the output state
  when it exits. `raw` skips the setpoint guards, so use it with care.

## Supported models

| Model | Range | OWON twin |
|---|---|---|
| DC310S | 0–30 V · 0–10 A | SPE3103 |
| DC605S | 0–60 V · 0–5 A | SPE6053 |

Tested on a DC310S on macOS. An unknown model is guarded at 30 V / 5 A.

<details>
<summary><b>Protocol</b>, for writing your own driver</summary>

CH340 USB serial (VID `1A86`, PID `7523`), 115200 baud 8N1. Commands end in
LF, replies in CR LF. Case-insensitive; a bad command returns `ERR`, and set
commands return nothing.

Queries: `*idn?` `output?` `voltage?` `current?` `voltage:limit?`
`current:limit?` `measure:voltage?` `measure:current?` `measure:power?`.
Sets: `voltage V` `current A` `voltage:limit V` `current:limit A` `output 1|0`.

</details>

## Agent skill

[`skills/kiprim`](skills/kiprim/SKILL.md) lets Claude Code or Codex drive the
supply with this CLI. It may not switch the output on unless you ask, and sets
protection before it raises the voltage.

```bash
ln -s "$PWD/skills/kiprim" ~/.claude/skills/kiprim
```

## Credits

Rust port of [pasrom/kiprim-psu](https://github.com/pasrom/kiprim-psu). Protocol
reverse-engineered by
[maximweb/kiprim-dc310s](https://github.com/maximweb/kiprim-dc310s).

MIT License, see [LICENSE](LICENSE).
