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
3. Set protection before raising the voltage, as in the next section. The supply accepts a voltage setpoint above OVP and only trips once
   the output exceeds it.
4. Use `--max-voltage` / `--max-current` to keep a load from being given
   more than it can take.
5. If you changed setpoints only to test something, restore the values from
   step 2 and show the user `kiprim status` at the end.
6. `raw` skips the setpoint guards. Use it only for queries or for commands
   the CLI does not have.

## Preparing the supply for a load

Get these from the user, or use what they already gave:

- **V**: the load's voltage.
- **I_run**: its normal running current.
- **I_stall** (if known): the most it can draw at once. For servos or motors,
  that is the datasheet stall current times the number that can stall
  together; a gripping hand can stall every finger at once.
- **I_max** (if known): the most the load's wiring or connectors can carry.

How the two current settings behave: at the current setpoint the supply holds
the current and lets the voltage drop, and the output stays on. That is the
real limiter. OCP switches the output off, as a backstop above the setpoint.
A stalled motor draws up to the setpoint and heats with the square of the
current, so a higher setpoint is not a safer one.

### Prepare (output stays OFF)

1. `kiprim status`, and note the values.
2. `kiprim set-vlimit` at V + 10%.
3. `kiprim set-climit` at I_run × 1.3.
4. `kiprim set-voltage` V, then `kiprim set-current` I_run: start low.
5. `kiprim status`, and show the user the setpoints, OVP, OCP and
   `Output : OFF`.

### Tune with the load connected

Only when the user asks to power the load and is there to watch:

1. Tell them the values, and switch on once they confirm.
2. Run `kiprim monitor --interval 0.1 --csv peak.csv` while they make the
   load do its hardest work (for a hand, a full grip on something solid).
3. If the measured voltage drops below about 95% of V during that, the supply
   is limiting the current. Raise `set-current` by about 20%, `set-climit`
   with it, and repeat. Never go above I_stall or I_max; if it still limits
   there, stop and tell the user.
4. Once the hardest work runs without the voltage dropping, set
   `set-current` at the highest current measured + 20% (capped at I_stall and
   I_max), and `set-climit` at that + 25%.
5. Switch off unless the user wants it left on, and show `kiprim status`.

`monitor` takes a few readings a second, so start-up surges of a few
milliseconds do not show in the CSV. A drop in voltage, or the load's
controller resetting, is the sign. If OCP trips on those surges while the
setpoint is right, raise OCP, not the setpoint.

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
