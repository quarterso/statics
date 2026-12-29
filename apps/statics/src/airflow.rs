//! Row 152: the cooling of an enclosure by air: `statics airflow --power "60 W" --rise "10 K" (--density "1.2 kg/m3" | --altitude "1500 m")
//! [--cp "1005 J/kg/K"] [--flow "0.005 m3/s" | --fan FAN.csv --system "50 Pa at 40 m3/h"] [--json]`.
//!
//! All the heat is taken to leave with the air: air rise = P / (rho cp Q), the needed airflow is Q = P / (rho cp dT), with dT the allowed rise of the air from the
//! inlet to the outlet. Nothing leaves through the walls in this sum, so it is on the safe side for the air and says nothing of the hot spots inside.
//! The density is typed (`--density`) or worked out from a typed altitude by the standard atmosphere (ISA, a standard day: T = 288.15 - 0.0065 h,
//! p = 101325 (T / 288.15)^5.25588, rho = p / (287.05 T); right in the lower atmosphere, 0 to 11000 m, and Not checked above it; a hot day has thinner air: type its
//! density). Both together, or neither, is refused. The specific heat of the air is 1005 J/(kg K) unless `--cp` says another, and the answer prints it.
//! The airflow that is on hand is typed (`--flow`, m3/s, L/s, m3/h or cfm), or is the operating point of a fan: `--fan` is a table `flow (m3/h), pressure (Pa)`
//! of the measured fan curve (any unit of flow and of pressure in the heading or the cell) ending with `end of the fan curve`, and `--system "50 Pa at 40 m3/h"` is the
//! pressure that the enclosure loses at one flow, taken to grow with the square of the flow. The meeting of the two curves is found by `operating` (row 149), and
//! only one stable meeting inside the measured curve is an operating point; any other case is Not checked with what was found. The fan is taken at its speed of
//! the curve and the air at the density that was typed (a fan curve is for one density).
//! Checks, when an airflow is on hand: the air rise at that flow against the allowed rise (margin in K), and the airflow against the needed one (margin in m3/s).
//! With no airflow the needed airflow is told and the checks are Not checked: nothing is passed on an airflow that nobody gave.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::shared;
use crate::tab;
use crate::verdict::{self, bad, parse_options, pretty, quantity, read_file, Check};

pub const END_FAN: &str = "end of the fan curve";
const USAGE: &str = "usage: statics airflow --power \"60 W\" --rise \"10 K\" (--density \"1.2 kg/m3\" | --altitude \"1500 m\") [--cp \"1005 J/kg/K\"] [--flow \"0.005 m3/s\" | --fan FAN.csv --system \"50 Pa at 40 m3/h\"] [--json]\n";
const CP: Kind = Kind([0, 2, -2, -1, 0]);
const FLOW: Kind = Kind([0, 3, -1, 0, 0]);
const FAN_COLS: [(&str, &[&str]); 2] = [("flow", &["flow", "airflow", "q", "volumeflow"]), ("pressure", &["pressure", "staticpressure", "dp", "head"])];

/// A flow: m3/s, L/s, m3/h and the like, or cfm (cubic feet a minute, 4.71947e-4 m3/s).
fn flow(name: &str, s: &str) -> Result<f64, String> {
    let t = s.trim();
    if let Some(n) = t.strip_suffix("cfm") {
        let v = shared::plain(n, name)?;
        return Ok(v * 0.028_316_846_592 / 60.);
    }
    quantity(name, t, FLOW)
}

/// The density of the standard atmosphere at a height in the lower atmosphere (0 to 11000 m).
fn isa(h: f64) -> f64 {
    let t = 288.15 - 0.0065 * h;
    101_325. * (t / 288.15).powf(5.25588) / (287.05 * t)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_options(args, USAGE, &["--power", "--rise", "--density", "--altitude", "--cp", "--flow", "--fan", "--system"]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, serde_json::Value, i32), String> {
        let Some(ps) = a.get("--power") else { return Err(format!("--power is needed.\n{USAGE}")) };
        let Some(rs) = a.get("--rise") else { return Err(format!("--rise is needed: the allowed rise of the air, as in 10 K.\n{USAGE}")) };
        let p = quantity("--power", ps, Kind::POWER)?;
        let dt = quantity("--rise", rs, Kind::HEAT)?;
        if p <= 0. { return Err("--power has to be more than 0.".into()) }
        if dt <= 0. { return Err("--rise has to be more than 0.".into()) }
        let (cp, cp_typed) = match a.get("--cp") { Some(s) => (quantity("--cp", s, CP)?, true), None => (1005., false) };
        if cp <= 0. { return Err("--cp has to be more than 0.".into()) }
        let mut out_of_range: Option<String> = None;
        let (rho, rho_from) = match (a.get("--density"), a.get("--altitude")) {
            (Some(_), Some(_)) => return Err("--density and --altitude are both there: say one of them.".into()),
            (None, None) => return Err(format!("--density or --altitude is needed: the density of the air is not assumed.\n{USAGE}")),
            (Some(d), None) => {
                let v = quantity("--density", d, Kind::DENSITY)?;
                if v <= 0. || v > 5. { return Err("--density has to be more than 0 and at most 5 kg/m3.".into()) }
                (v, format!("typed, {} kg/m3", number(v)))
            }
            (None, Some(h)) => {
                let v = quantity("--altitude", h, Kind::LENGTH)?;
                if !(0. ..=11_000.).contains(&v) { out_of_range = Some(format!("the altitude {} m is outside 0 to 11000 m, where the formula of the standard atmosphere used here holds", number(v))) }
                let r = isa(v.clamp(0., 11_000.));
                (r, format!("standard atmosphere at {} m, {} kg/m3", number(v), number(r)))
            }
        };
        if let Some(why) = out_of_range {
            let c = vec![Check::not_checked("air density", why)];
            let o = format!("Enclosure cooling\n{}Result: not checked\n", verdict::checks_text(&c));
            return Ok((o, json!({"result": "not checked", "exit": 5, "checks": verdict::checks_json(&c)}), 5));
        }
        let need = p / (rho * cp * dt);
        // The airflow on hand.
        let mut on_hand: Result<Option<(f64, String)>, String> = Ok(None);
        match (a.get("--flow"), a.get("--fan"), a.get("--system")) {
            (Some(_), Some(_), _) => return Err("--flow and --fan are both there: say one of them.".into()),
            (Some(f), None, None) => {
                let q = flow("--flow", f)?;
                if q <= 0. { return Err("--flow has to be more than 0.".into()) }
                on_hand = Ok(Some((q, format!("typed, {} m3/s", number(q)))));
            }
            (Some(_), None, Some(_)) => return Err("--system goes with --fan.".into()),
            (None, Some(_), None) => return Err("--fan needs --system: the pressure that the enclosure loses at one flow.".into()),
            (None, None, Some(_)) => return Err("--system goes with --fan.".into()),
            (None, Some(fan), Some(sys)) => {
                let Some((sp, sq)) = sys.split_once(" at ") else { return Err(format!("--system \"{sys}\" has to be a pressure, the word at and a flow, as in 50 Pa at 40 m3/h.")) };
                let (sp, sq) = (quantity("--system pressure", sp, Kind::PRESSURE)?, flow("--system flow", sq)?);
                if sp < 0. || sq <= 0. { return Err("--system: the pressure is 0 or more and the flow more than 0.".into()) }
                let t = tab::read_with(&read_file(fan)?, END_FAN, "fan curve", &FAN_COLS, |c| match c { "flow" => &[FLOW], "pressure" => &[Kind::PRESSURE], _ => &[] }).map_err(|e| format!("{fan}: {e}"))?;
                if t.at[0].is_none() || t.at[1].is_none() { return Err(format!("{fan}: the fan curve needs the columns flow and pressure.")) }
                if t.rows.len() < 2 { return Err(format!("{fan}: the fan curve needs two points at least.")) }
                let (uf, up) = (shared::col_unit(&t, 0, &None).map_err(|e| format!("{fan}: {e}"))?, shared::col_unit(&t, 1, &None).map_err(|e| format!("{fan}: {e}"))?);
                let mut text = String::from("Statics operating 1\n");
                let mut last: Option<f64> = None;
                for r in &t.rows {
                    let at = |m: String| format!("{fan}: line {}: {m}", r.line);
                    let q = shared::cell(t.cell(r, 0), FLOW, &uf, "flow", "a unit in the heading").map_err(&at)?;
                    let pr = shared::cell(t.cell(r, 1), Kind::PRESSURE, &up, "pressure", "a unit in the heading").map_err(&at)?;
                    if q < 0. || pr < 0. { return Err(at("a flow and a pressure are 0 or more.".into())) }
                    if last.is_some_and(|l| q <= l) { return Err(at("the flows have to go up from one point to the next.".into())) }
                    last = Some(q);
                    text += &format!("device point = {q:e} m3/s, {pr:e} Pa\n");
                }
                text += &format!("system static head = 0 Pa\nsystem loss = {sp:e} Pa at {sq:e} m3/s\nend of the duty\n");
                let duty = crate::operating::parse(&text).map_err(|e| format!("the fan curve and the system: {e}"))?;
                let found = crate::operating::find(&duty).map_err(|e| format!("the fan curve and the system: {e}"))?;
                let stable: Vec<_> = found.crossings.iter().filter(|c| c.inside && c.stable).collect();
                on_hand = if stable.len() == 1 {
                    Ok(Some((stable[0].q, format!("operating point of the fan: {} m3/s at {} Pa", number(stable[0].q), number(stable[0].h)))))
                } else {
                    Err(format!("the fan curve and the system curve meet {} time{} as a stable point inside the measured curve ({} meetings in all, over {} to {} m3/s): no operating point was taken", stable.len(), if stable.len() == 1 { "" } else { "s" }, found.crossings.len(), number(found.range.0), number(found.range.1)))
                };
            }
            (None, None, None) => {}
        }
        let mut checks: Vec<Check> = vec![];
        let mut hand_q: Option<f64> = None;
        match &on_hand {
            Ok(Some((q, how))) => {
                hand_q = Some(*q);
                let rise = p / (rho * cp * q);
                checks.push(Check::at_most("air rise at the airflow on hand", rise, dt, "K", format!("{} K at {} m3/s ({how}) against at most {} K", number(rise), number(*q), number(dt))));
                checks.push(Check::at_least("airflow on hand against the needed airflow", *q, need, "m3/s", format!("{} m3/s ({how}) against at least {} m3/s", number(*q), number(need))));
            }
            Ok(None) => {
                for n in ["air rise at the airflow on hand", "airflow on hand against the needed airflow"] { checks.push(Check::not_checked(n, "no airflow was typed (--flow, or --fan with --system), so the needed airflow is told and nothing is passed.")) }
            }
            Err(why) => {
                for n in ["air rise at the airflow on hand", "airflow on hand against the needed airflow"] { checks.push(Check::not_checked(n, why.clone())) }
            }
        }
        let code = verdict::code(&checks);
        let mut o = format!("Enclosure cooling: {} W, allowed air rise {} K, density {} ({}), cp {} J/(kg K){}\n", number(p), number(dt), number(rho), rho_from, number(cp), if cp_typed { " (typed)" } else { " (air, taken here: --cp says another)" });
        o += &format!("Needed airflow: {} m3/s ({} m3/h, {} L/s). Method: all the heat leaves with the air, dT = P / (rho cp Q); nothing goes through the walls and no hot spot inside is looked at.\n", number(need), number(need * 3600.), number(need * 1000.));
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "units": {"airflow": "m3/s", "rise": "K", "density": "kg/m3", "cp": "J/kg/K"}, "density": rho, "cp": cp, "needed_airflow": need, "airflow_on_hand": hand_q,
            "air_rise_at_airflow_on_hand": hand_q.map(|q| p / (rho * cp * q)), "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
