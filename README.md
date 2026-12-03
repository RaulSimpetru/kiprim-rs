# kiprim-rs

A single-binary CLI for the KIPRIM DC-series bench power supplies over USB serial.

| Model  | Range           | OWON equivalent |
|--------|-----------------|-----------------|
| DC310S | 0–30 V / 0–10 A | SPE3103         |
| DC605S | 0–60 V / 0–5 A  | SPE6053         |

The model is detected from `*idn?` and the voltage/current guards follow it.
Tested on a DC310S (firmware V5.2.0) on macOS; the CH340 driver is built into
macOS, and Linux has the in-tree `ch341` module.

This is a Rust port of [pasrom/kiprim-psu](https://github.com/pasrom/kiprim-psu)
(Python). The protocol was reverse-engineered by
[maximweb/kiprim-dc310s](https://github.com/maximweb/kiprim-dc310s).

## Install

Download a binary for macOS, Linux (static, x86_64 and ARM64) or Windows from
[Releases](https://github.com/RaulSimpetru/kiprim-rs/releases), or build it:

```bash
brew install raulsimpetru/tap/kiprim
# or
cargo install --git https://github.com/RaulSimpetru/kiprim-rs
```

The release binary is about 400 KB. The macOS binaries are signed with a
Developer ID and notarized.

## Agent skill

[`skills/kiprim`](skills/kiprim/SKILL.md) teaches Claude Code or Codex to drive the
supply with this CLI, with rules for when it may switch the output on. Link it in:

```bash
ln -s "$PWD/skills/kiprim" ~/.claude/skills/kiprim
```

## Use

```bash
kiprim status                       # model, setpoints, OVP/OCP, live V/I/P
kiprim measure                      # live V I P
kiprim set-voltage 5                # setpoint, checked against the guard and read back
kiprim set-current 0.5
kiprim set-vlimit 5.5               # over-voltage protection
kiprim set-climit 0.6               # over-current protection
kiprim output on                    # asks for confirmation unless --yes
kiprim output off
kiprim monitor --interval 0.5 --duration 60 --csv run.csv
kiprim raw "*idn?"                  # any SCPI command; queries end in ?
```

Global options: `--port` (default: the single attached CH340, VID 1A86 PID 7523),
`--max-voltage`, `--max-current`. The guards can only be lowered below the
model's range, never raised.

## Safety

- The output is never switched on without confirmation: `output on` and a
  `raw` command that would switch it on both ask unless `--yes` is given.
- Setpoints outside `[0, guard]`, and values that are not numbers, are refused
  before anything is sent.
- The supply accepts a voltage setpoint above OVP and only trips once the
  output exceeds it. Set OVP and OCP for the load before you raise the setpoint.
- `raw` sends the command as written and skips the setpoint guards.
- The CLI never changes the output state on exit.

## Protocol

CH340 USB-serial, 115200 baud 8N1. Commands end in LF and replies in CR LF.
Commands are case-insensitive, and an invalid command returns `ERR`.

## License

MIT, see [LICENSE](LICENSE).
