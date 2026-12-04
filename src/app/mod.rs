//! Caso de uso: comparar cada par y resumir el código de salida.
use crate::domain::equiv::{compare, CompareError, Mode, Side, Verdict};
pub use crate::domain::result::{ErrorBody, ErrorTag, Outcome, PairResult};
use crate::domain::syntax::parse;
use crate::ports::Pair;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub mode: Mode,
    pub subset: bool,
    pub max_states: usize,
}

fn error(msg: String) -> Outcome {
    Outcome::Error(ErrorBody {
        result: ErrorTag::Error,
        error: msg,
    })
}

fn side(s: Side) -> &'static str {
    match s {
        Side::A => "A",
        Side::B => "B",
    }
}

pub fn check(pairs: &[Pair], opt: Options) -> Vec<PairResult> {
    pairs
        .iter()
        .map(|p| {
            let outcome = match (parse(&p.a), parse(&p.b)) {
                (Err(e), _) => error(format!("A: {e}")),
                (_, Err(e)) => error(format!("B: {e}")),
                (Ok(a), Ok(b)) => match compare(&a, &b, opt.mode, opt.subset, opt.max_states) {
                    Ok(v) => Outcome::Verdict(v),
                    Err(CompareError::AmbiguousAnchors(s)) => error(format!(
                        "{}: con --search, un ancla junto a una alternativa de primer nivel es ambigua; agrupá con (?:...)",
                        side(s)
                    )),
                },
            };
            PairResult { origin: p.origin.clone(), a: p.a.clone(), b: p.b.clone(), outcome }
        })
        .collect()
}

/// 1 si hubo errores, 2 si algún par difiere, 3 si alguno quedó sin veredicto, 0 si no.
pub fn exit_code(results: &[PairResult]) -> u8 {
    let any = |f: &dyn Fn(&Outcome) -> bool| results.iter().any(|r| f(&r.outcome));
    if any(&|o| matches!(o, Outcome::Error(_))) {
        1
    } else if any(&|o| matches!(o, Outcome::Verdict(Verdict::Differs { .. }))) {
        2
    } else if any(&|o| matches!(o, Outcome::Verdict(Verdict::TooBig { .. }))) {
        3
    } else {
        0
    }
}
