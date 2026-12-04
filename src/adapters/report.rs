//! Presentación en texto o JSON.
use crate::app::{Outcome, PairResult};
use crate::domain::equiv::{Side, Verdict};
use crate::ports::Reporter;
use std::fmt::Write;

/// Muestra el testigo entre comillas con escapes visibles.
pub fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(o, "\\u{{{:x}}}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub struct Text {
    pub subset: bool,
}

impl Reporter for Text {
    fn report(&self, results: &[PairResult]) -> String {
        let mut o = String::new();
        let many = results.len() > 1;
        for r in results {
            let prefix = if many {
                format!("{}: ", r.origin)
            } else {
                String::new()
            };
            match &r.outcome {
                Outcome::Verdict(Verdict::Equivalent { states }) => {
                    let what = if self.subset {
                        "todo lo que acepta A lo acepta B"
                    } else {
                        "equivalentes"
                    };
                    let unit = if *states == 1 {
                        "par de estados explorado"
                    } else {
                        "pares de estados explorados"
                    };
                    let _ = writeln!(o, "{prefix}{what} ({states} {unit})");
                }
                Outcome::Verdict(Verdict::Differs {
                    witness,
                    accepted_by,
                    ..
                }) => {
                    let (yes, no) = match accepted_by {
                        Side::A => ("A", "B"),
                        Side::B => ("B", "A"),
                    };
                    let _ = writeln!(
                        o,
                        "{prefix}distintas: {} lo acepta {yes} y no {no} (testigo más corto)",
                        quote(witness)
                    );
                    if !many {
                        let _ = writeln!(o, "  A: {}\n  B: {}", r.a, r.b);
                    }
                }
                Outcome::Verdict(Verdict::TooBig { states }) => {
                    let _ = writeln!(o, "{prefix}sin veredicto: se superaron {states} pares de estados (subí --max-states)");
                }
                Outcome::Error(e) => {
                    let _ = writeln!(o, "{prefix}error: {}", e.error);
                }
            }
        }
        o
    }
}

pub struct Json;

impl Reporter for Json {
    fn report(&self, results: &[PairResult]) -> String {
        serde_json::to_string_pretty(results).expect("resultados serializables") + "\n"
    }
}
