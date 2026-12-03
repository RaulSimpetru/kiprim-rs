//! kiprim: control a KIPRIM DC310S / DC605S bench supply over USB serial.
//! Protocol (from pasrom/kiprim-psu, maximweb/kiprim-dc310s): CH340 bridge,
//! 115200 8N1, commands end in LF, replies end in CRLF, bad command -> "ERR".

use std::io::{BufRead, BufReader, Read, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, process, thread};

type Res<T> = Result<T, String>;

const CH340: (u16, u16) = (0x1A86, 0x7523);
const VERIFY_TOL: f64 = 0.05;

const USAGE: &str = "usage: kiprim [--port P] [--max-voltage V] [--max-current A] <command>

commands:
  status                         identity, setpoints, OVP/OCP, live V/I/P
  measure                        live V I P
  set-voltage V | set-current A  setpoint (guarded, readback-verified)
  set-vlimit V  | set-climit A   over-voltage / over-current protection
  output on|off [--yes]          on asks for confirmation unless --yes
  monitor [--interval S] [--duration S] [--csv FILE]
  raw \"CMD\" [--yes]              send one SCPI command (queries end in ?)";

/// (max V, max A) per model; unknown models get the safe intersection.
fn ceiling(model: &str) -> (f64, f64) {
    match model {
        "DC310S" => (30.0, 10.0),
        "DC605S" => (60.0, 5.0),
        _ => (30.0, 5.0),
    }
}

/// True if a raw command line would switch the output on.
fn enables_output(cmd: &str) -> bool {
    cmd.lines().any(|l| {
        let w: Vec<String> = l.split_whitespace().map(str::to_lowercase).collect();
        w.len() == 2 && w[0] == "output" && (w[1] == "1" || w[1] == "on")
    })
}

fn check(name: &str, v: f64, max: f64) -> Res<()> {
    if v.is_finite() && (0.0..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{name} {v} outside guard [0, {max}]"))
    }
}

struct Psu {
    rx: BufReader<Box<dyn serialport::SerialPort>>,
    port: String,
    model: String,
    max_v: f64,
    max_a: f64,
}

impl Psu {
    fn open(port: Option<String>, req_v: Option<f64>, req_a: Option<f64>) -> Res<Psu> {
        let port = match port {
            Some(p) => p,
            None => autodetect()?,
        };
        let sp = serialport::new(&port, 115_200)
            .timeout(Duration::from_millis(1500))
            .open()
            .map_err(|e| format!("could not open {port}: {e}"))?;
        thread::sleep(Duration::from_millis(300)); // CH340 settles after open
        sp.clear(serialport::ClearBuffer::All).ok();
        let mut psu = Psu { rx: BufReader::new(sp), port, model: String::new(), max_v: 0.0, max_a: 0.0 };
        let idn = psu.query("*idn?")?;
        psu.model = idn.split(',').nth(1).unwrap_or("").trim().to_string();
        let (cv, ca) = ceiling(&psu.model);
        if !matches!(psu.model.as_str(), "DC310S" | "DC605S") {
            eprintln!("warning: unknown model '{}', guarding at {cv} V / {ca} A", psu.model);
        }
        // A requested guard can only tighten the model ceiling.
        psu.max_v = req_v.map_or(cv, |v| v.min(cv));
        psu.max_a = req_a.map_or(ca, |a| a.min(ca));
        Ok(psu)
    }

    fn tx(&mut self, cmd: &str) -> Res<()> {
        let sp = self.rx.get_mut();
        sp.clear(serialport::ClearBuffer::Input).ok();
        sp.write_all(format!("{cmd}\n").as_bytes()).map_err(|e| e.to_string())?;
        sp.flush().map_err(|e| e.to_string())
    }

    fn query(&mut self, cmd: &str) -> Res<String> {
        self.tx(cmd)?;
        // The device always answers; an empty line twice means the link is gone.
        for _ in 0..2 {
            let mut line = String::new();
            let _ = self.rx.read_line(&mut line);
            let r = line.trim();
            if r.eq_ignore_ascii_case("ERR") {
                return Err(format!("device rejected '{cmd}'"));
            }
            if !r.is_empty() {
                return Ok(r.to_string());
            }
        }
        Err(format!("no response to '{cmd}' (timeout)"))
    }

    fn num(&mut self, cmd: &str) -> Res<f64> {
        let r = self.query(cmd)?;
        r.parse().map_err(|_| format!("non-numeric reply to '{cmd}': {r:?}"))
    }

    /// Set commands get no reply; look for a stray ERR without blocking.
    fn write(&mut self, cmd: &str) -> Res<()> {
        self.tx(cmd)?;
        thread::sleep(Duration::from_millis(100));
        let sp = self.rx.get_mut();
        let n = sp.bytes_to_read().unwrap_or(0) as usize;
        if n > 0 {
            let mut buf = vec![0; n];
            let _ = sp.read_exact(&mut buf);
            if String::from_utf8_lossy(&buf).to_uppercase().contains("ERR") {
                return Err(format!("device rejected '{cmd}'"));
            }
        }
        Ok(())
    }

    fn set(&mut self, name: &str, v: f64, max: f64) -> Res<f64> {
        check(name, v, max)?;
        self.write(&format!("{name} {v:.3}"))?;
        let got = self.num(&format!("{name}?"))?;
        if (got - v).abs() > VERIFY_TOL {
            return Err(format!("{name} readback {got} != requested {v}"));
        }
        Ok(got)
    }

    fn measure(&mut self) -> Res<(f64, f64, f64)> {
        Ok((
            self.num("measure:voltage?")?,
            self.num("measure:current?")?,
            self.num("measure:power?")?,
        ))
    }

    fn output_on(&mut self) -> Res<bool> {
        Ok(self.query("output?")?.to_uppercase().starts_with("ON"))
    }
}

fn autodetect() -> Res<String> {
    let ports: Vec<String> = serialport::available_ports()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| matches!(&p.port_type, serialport::SerialPortType::UsbPort(u) if (u.vid, u.pid) == CH340))
        .map(|p| p.port_name)
        .filter(|n| !n.starts_with("/dev/tty.")) // macOS lists cu.* and tty.* for one device
        .collect();
    match ports.as_slice() {
        [p] => Ok(p.clone()),
        [] => Err("no CH340 device found; is the supply plugged in? (or pass --port)".into()),
        _ => Err(format!("several CH340 devices {ports:?}; pass --port")),
    }
}

fn confirm(prompt: &str) -> bool {
    eprint!("{prompt} [y/N] ");
    let mut s = String::new();
    std::io::stdin().read_line(&mut s).is_ok() && matches!(s.trim().to_lowercase().as_str(), "y" | "yes")
}

/// Pull `--name value` out of args.
fn opt(args: &mut Vec<String>, name: &str) -> Res<Option<String>> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) if i + 1 < args.len() => {
            let v = args.remove(i + 1);
            args.remove(i);
            Ok(Some(v))
        }
        Some(_) => Err(format!("{name} needs a value")),
    }
}

fn flag(args: &mut Vec<String>, name: &str) -> bool {
    let n = args.len();
    args.retain(|a| a != name && !(name == "--yes" && a == "-y"));
    args.len() != n
}

fn f(s: Option<String>, name: &str) -> Res<Option<f64>> {
    s.map(|v| v.parse::<f64>().map_err(|_| format!("{name}: not a number: {v}"))).transpose()
}

fn run() -> Res<()> {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || flag(&mut args, "--help") || flag(&mut args, "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let port = opt(&mut args, "--port")?;
    let max_v = f(opt(&mut args, "--max-voltage")?, "--max-voltage")?;
    let max_a = f(opt(&mut args, "--max-current")?, "--max-current")?;
    let interval = f(opt(&mut args, "--interval")?, "--interval")?.unwrap_or(1.0);
    let duration = f(opt(&mut args, "--duration")?, "--duration")?.unwrap_or(0.0);
    let csv = opt(&mut args, "--csv")?;
    let yes = flag(&mut args, "--yes");
    let val = |i: usize| -> Res<f64> {
        let s = args.get(i).ok_or("missing value")?;
        s.parse().map_err(|_| format!("not a number: {s}"))
    };

    let mut p = Psu::open(port, max_v, max_a)?;
    match args[0].as_str() {
        "status" => {
            println!("IDN         : {}", p.query("*idn?")?);
            println!("Model       : {}  (guard {} V / {} A)", p.model, p.max_v, p.max_a);
            println!("Port        : {}", p.port);
            println!("Output      : {}", if p.output_on()? { "ON" } else { "OFF" });
            println!("Setpoint    : {:.3} V   {:.3} A", p.num("voltage?")?, p.num("current?")?);
            println!("Protection  : OVP {:.3} V   OCP {:.3} A", p.num("voltage:limit?")?, p.num("current:limit?")?);
            let (v, a, w) = p.measure()?;
            println!("Measured    : {v:.3} V   {a:.3} A   {w:.3} W");
        }
        "measure" => {
            let (v, a, w) = p.measure()?;
            println!("{v:.3} V   {a:.3} A   {w:.3} W");
        }
        "set-voltage" => { let m = p.max_v; println!("voltage = {:.3} V", p.set("voltage", val(1)?, m)?) }
        "set-current" => { let m = p.max_a; println!("current = {:.3} A", p.set("current", val(1)?, m)?) }
        "set-vlimit" => {
            let m = p.max_v;
            check("OVP", val(1)?, m)?;
            p.write(&format!("voltage:limit {:.3}", val(1)?))?;
            println!("OVP = {:.3} V", p.num("voltage:limit?")?);
        }
        "set-climit" => {
            let m = p.max_a;
            check("OCP", val(1)?, m)?;
            p.write(&format!("current:limit {:.3}", val(1)?))?;
            println!("OCP = {:.3} A", p.num("current:limit?")?);
        }
        "output" => {
            let on = match args.get(1).map(String::as_str) {
                Some("on") => true,
                Some("off") => false,
                _ => return Err("output on|off".into()),
            };
            if on && !yes {
                let (v, a) = (p.num("voltage?")?, p.num("current?")?);
                if !confirm(&format!("Enable output at {v:.3} V / {a:.3} A?")) {
                    println!("aborted; output unchanged");
                    return Ok(());
                }
            }
            p.write(if on { "output 1" } else { "output 0" })?;
            println!("output = {}", if p.output_on()? { "ON" } else { "OFF" });
        }
        "monitor" => {
            let mut out = match &csv {
                Some(path) => Some(fs::File::create(path).map_err(|e| format!("{path}: {e}"))?),
                None => None,
            };
            let header = "timestamp;voltage_V;current_A;power_W";
            if let Some(o) = out.as_mut() { writeln!(o, "{header}").map_err(|e| e.to_string())?; }
            println!("{}", header.replace(';', "  "));
            let start = Instant::now();
            loop {
                let (v, a, w) = p.measure()?;
                let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
                println!("{ts:14.3}  {v:8.3}  {a:8.3}  {w:8.3}");
                if let Some(o) = out.as_mut() {
                    writeln!(o, "{ts:.3};{v:.3};{a:.3};{w:.3}").map_err(|e| e.to_string())?;
                }
                if duration > 0.0 && start.elapsed().as_secs_f64() >= duration { break; }
                thread::sleep(Duration::from_secs_f64(interval));
            }
        }
        "raw" => {
            let cmd = args.get(1).ok_or("raw needs a command")?.clone();
            if enables_output(&cmd) && !yes && !confirm(&format!("'{cmd}' enables the output. Proceed?")) {
                println!("aborted; output unchanged");
                return Ok(());
            }
            if cmd.trim_end().ends_with('?') { println!("{}", p.query(&cmd)?) } else { p.write(&cmd)?; println!("(sent)") }
        }
        other => return Err(format!("unknown command '{other}'\n\n{USAGE}")),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guards() {
        assert_eq!(ceiling("DC310S"), (30.0, 10.0));
        assert_eq!(ceiling("XYZ"), (30.0, 5.0));
        assert!(check("v", 9.0, 30.0).is_ok());
        assert!(check("v", 31.0, 30.0).is_err());
        assert!(check("v", -1.0, 30.0).is_err());
        assert!(check("v", f64::NAN, 30.0).is_err());
    }

    #[test]
    fn raw_output_detection() {
        assert!(enables_output("OUTPUT 1"));
        assert!(enables_output(" output on "));
        assert!(enables_output("voltage 5\noutput 1"));
        assert!(!enables_output("output 0"));
        assert!(!enables_output("output?"));
    }
}
