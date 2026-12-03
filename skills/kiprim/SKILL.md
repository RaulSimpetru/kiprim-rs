---
name: kiprim
description: Use when controlling a KIPRIM DC310S or DC605S bench power supply (OWON SPE3103 / SPE6053) over USB with the `kiprim` CLI, for example reading voltage, current or power, changing setpoints or OVP/OCP, switching the output, or logging current to CSV while a device runs from the supply.
---

# KIPRIM bench power supply

`kiprim` is a single binary (https://github.com/RaulSimpetru/kiprim-rs).
Install it with `brew install raulsimpetru/tap/kiprim` or
`cargo install --git https://github.com/RaulSimpetru/kiprim-rs`.
If `kiprim` is not on PATH, try `/opt/homebrew/bin/kiprim` or `~/.cargo/bin/kiprim`.

It finds the supply by its CH340 USB bridge (VID 1A86, PID 7523); pass
`--port` when more than one CH340 is attached. The model comes from `*idn?`,
and the guards follow it: DC310S 30 V / 10 A, DC605S 60 V / 5 A.

## Rules

1. **Never switch the output on unless the user asked for it in this
   conversation**, and only after you have told them the voltage, current
   limit, OVP and OCP it will start with. A device may be connected. Do not
   pass `--yes` on your own initiative. "Get it ready", "check it works" or
   "set it up for X" is not a request to switch it on: prepare it as below
   and leave the output OFF.
2. Run `kiprim status` before changing anything, and note the values so you
   can put them back.
3. Set protection before raising the voltage, using the numbers in the next
   section. The supply accepts a voltage setpoint above OVP and only trips once
   the output exceeds it.
4. Use `--max-voltage` / `--max-current` to keep a load from being given
   more than it can take.
5. If you changed setpoints only to test something, restore the values from
   step 2 and show the user `kiprim status` at the end.
6. `raw` skips the setpoint guards. Use it only for queries or for commands
   the CLI does not have.

## Preparing the supply for a load

Given the load's voltage V and its normal maximum current I:

| Setting | Value | Why |
|---|---|---|
| `set-voltage` | V | the load's voltage |
| `set-vlimit` (OVP) | V + 10% | trips on an overshoot without tripping on normal ripple |
| `set-current` | I + 30% | room for start-up and motor surges; above this the supply limits current and the voltage sags |
| `set-climit` (OCP) | `set-current` + 10% | a backstop that cuts the output if current limiting fails |

Example: 6 V, 1.5 A load → voltage 6, OVP 6.6, current 1.95, OCP 2.15.
Round to two decimals. If the user gives a hard maximum for the load or its
wiring, keep both current values at or below it, even if that leaves less
headroom, and say so.

1. `kiprim status`, and note the values.
2. `kiprim set-vlimit` and `kiprim set-climit` from the table.
3. `kiprim set-voltage` and `kiprim set-current` from the table.
4. `kiprim status` again, and show the user the setpoints, OVP, OCP and
   `Output : OFF`.

The CLI reads each setpoint back, so a command that exits 0 took effect.

## Commands

| Command | Does |
|---|---|
| `kiprim status` | identity, output state, setpoints, OVP/OCP, live V/I/P |
| `kiprim measure` | live `V A W` |
| `kiprim set-voltage V` / `set-current A` | setpoint, guarded and read back |
| `kiprim set-vlimit V` / `set-climit A` | over-voltage / over-current protection |
| `kiprim output on\|off [--yes]` | `on` asks for confirmation unless `--yes` |
| `kiprim monitor --interval S --duration S --csv F` | log V/I/P, `;`-separated CSV |
| `kiprim raw "CMD"` | one SCPI command; queries end in `?` (e.g. `output?`) |

The CLI never changes the output state on exit. If you switched the output on
for a task, switch it off at the end unless the user wants it left on.

For logging that runs longer than a few minutes, start `monitor` detached
with `--csv` and read the file afterwards instead of watching the terminal.

## Protocol

For writing it in another language: 115200 baud 8N1, commands end in LF,
replies in CR LF. Commands are case-insensitive; an invalid command returns
`ERR`, and set commands return nothing. Queries: `*idn?`, `output?`,
`voltage?`, `current?`, `voltage:limit?`, `current:limit?`,
`measure:voltage?`, `measure:current?`, `measure:power?`. Sets: `voltage V`,
`current A`, `voltage:limit V`, `current:limit A`, `output 1|0`.
