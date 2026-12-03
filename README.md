# kiprim

**Run a KIPRIM bench supply from your terminal.**

One small binary for the DC310S and DC605S over USB. Read voltage and current,
set limits, switch the output and log to CSV, with guards that keep a mistyped
number away from your load.

~400 KB, no runtime · macOS · Linux · Windows · no driver install · MIT

[Releases](https://github.com/RaulSimpetru/kiprim-rs/releases) ·
[Homebrew tap](https://github.com/RaulSimpetru/homebrew-tap) ·
[Agent skill](skills/kiprim/SKILL.md)

## Install

**macOS (Homebrew)**

```bash
brew install raulsimpetru/tap/kiprim
```

Builds from source in a few seconds. Also works with Homebrew on Linux.

**Linux**

Download `kiprim-<version>-x86_64-unknown-linux-musl.tar.gz` (or `aarch64-…`
for ARM64, e.g. a Raspberry Pi) from
[Releases](https://github.com/RaulSimpetru/kiprim-rs/releases), then:

```bash
tar xzf kiprim-*.tar.gz && sudo mv kiprim /usr/local/bin/
```

The binaries are static, and the `ch341` driver is in the kernel.

**Windows**

Download `kiprim-<version>-x86_64-pc-windows-msvc.zip` from
[Releases](https://github.com/RaulSimpetru/kiprim-rs/releases). Windows names
the port `COMn`; pass it with `--port` if autodetect does not find it.

**Cargo**

```bash
cargo install --git https://github.com/RaulSimpetru/kiprim-rs
```

## First run

Plug in the supply. `kiprim` finds its CH340 USB bridge on its own and reads
the model, so the guards match the hardware.

```console
$ kiprim status
IDN         : KIPRIM,DC310S,26280034,FV:V5.2.0
Model       : DC310S  (guard 30 V / 10 A)
Port        : /dev/cu.usbserial-110
Output      : OFF
Setpoint    : 9.000 V   5.000 A
Protection  : OVP 9.500 V   OCP 5.200 A
Measured    : 0.000 V   0.000 A   0.000 W
```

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

## Protocol

CH340 USB serial (VID `1A86`, PID `7523`), 115200 baud 8N1. Commands end in
LF, replies in CR LF. Case-insensitive; a bad command returns `ERR`, and set
commands return nothing.

Queries: `*idn?` `output?` `voltage?` `current?` `voltage:limit?`
`current:limit?` `measure:voltage?` `measure:current?` `measure:power?`.
Sets: `voltage V` `current A` `voltage:limit V` `current:limit A` `output 1|0`.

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
