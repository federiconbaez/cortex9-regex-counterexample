//! Equivalencia e inclusión por búsqueda en anchura sobre pares de derivadas (producto de autómatas).
use super::charset::{minterm_representatives, CharSet};
use super::syntax::Pattern;
use super::term::{Id, Terms, EPS};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// La regex debe abarcar el string entero.
    Full,
    /// La regex puede aparecer en cualquier parte (salvo anclas).
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    A,
    B,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Verdict {
    /// Mismo lenguaje (o, con `subset`, L(A) ⊆ L(B)).
    Equivalent {
        states: usize,
    },
    /// `witness` lo acepta solo `accepted_by`. Es de longitud mínima.
    Differs {
        witness: String,
        accepted_by: Side,
        states: usize,
    },
    TooBig {
        states: usize,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CompareError {
    /// Con `--search`, `^a|b` no significa `^(a|b)`: se pide agrupar.
    AmbiguousAnchors(Side),
}

/// Par de estados del producto: (derivada de A, derivada de B).
type PairId = (Id, Id);

pub fn build(t: &mut Terms, p: &Pattern, mode: Mode) -> Id {
    let core = t.from_ast(&p.ast);
    if mode == Mode::Full {
        return core;
    }
    let any = t.set(CharSet::all());
    let any_star = t.star(any);
    let left = if p.anchored_start { EPS } else { any_star };
    let right = if p.anchored_end { EPS } else { any_star };
    let tail = t.cat(core, right);
    t.cat(left, tail)
}

pub fn compare(
    a: &Pattern,
    b: &Pattern,
    mode: Mode,
    subset: bool,
    max_states: usize,
) -> Result<Verdict, CompareError> {
    if mode == Mode::Search {
        for (p, side) in [(a, Side::A), (b, Side::B)] {
            if p.top_level_alt && (p.anchored_start || p.anchored_end) {
                return Err(CompareError::AmbiguousAnchors(side));
            }
        }
    }
    let mut t = Terms::default();
    let ra = build(&mut t, a, mode);
    let rb = build(&mut t, b, mode);
    let mut sets = Vec::new();
    t.sets(ra, &mut sets);
    t.sets(rb, &mut sets);
    sets.sort();
    sets.dedup();
    let alphabet = minterm_representatives(&sets);

    let mut parent: HashMap<PairId, Option<(PairId, char)>> = HashMap::new();
    let mut queue = VecDeque::new();
    parent.insert((ra, rb), None);
    queue.push_back((ra, rb));
    while let Some(pair) = queue.pop_front() {
        let (x, y) = pair;
        let (nx, ny) = (t.nullable(x), t.nullable(y));
        let differs = if subset { nx && !ny } else { nx != ny };
        if differs {
            let mut w = Vec::new();
            let mut cur = pair;
            while let Some(Some((prev, c))) = parent.get(&cur) {
                w.push(*c);
                cur = *prev;
            }
            w.reverse();
            let side = if nx { Side::A } else { Side::B };
            return Ok(Verdict::Differs {
                witness: w.into_iter().collect(),
                accepted_by: side,
                states: parent.len(),
            });
        }
        if x == y {
            continue; // mismo término: mismo lenguaje de aquí en adelante
        }
        for &c in &alphabet {
            let next = (t.derive(x, c), t.derive(y, c));
            if let std::collections::hash_map::Entry::Vacant(e) = parent.entry(next) {
                e.insert(Some((pair, c)));
                queue.push_back(next);
                if parent.len() > max_states {
                    return Ok(Verdict::TooBig {
                        states: parent.len(),
                    });
                }
            }
        }
    }
    Ok(Verdict::Equivalent {
        states: parent.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::syntax::parse;

    fn cmp(a: &str, b: &str, mode: Mode, subset: bool) -> Verdict {
        compare(
            &parse(a).unwrap(),
            &parse(b).unwrap(),
            mode,
            subset,
            100_000,
        )
        .unwrap()
    }

    fn witness(v: &Verdict) -> (&str, Side) {
        match v {
            Verdict::Differs {
                witness,
                accepted_by,
                ..
            } => (witness, *accepted_by),
            other => panic!("se esperaba testigo: {other:?}"),
        }
    }

    #[test]
    fn classic_equivalences() {
        for (a, b) in [
            ("(a|b)*", "(a*b*)*"),
            ("a*a", "aa*"),
            ("(ab)*a", "a(ba)*"),
            ("\\d+", "[0-9][0-9]*"),
            ("(x|y)?z", "z|xz|yz"),
            ("a{2,4}", "aa|aaa|aaaa"),
        ] {
            assert!(
                matches!(cmp(a, b, Mode::Full, false), Verdict::Equivalent { .. }),
                "{a} vs {b}"
            );
        }
    }

    #[test]
    fn shortest_readable_witness() {
        let v = cmp(
            "[a-z]+@[a-z]+\\.com",
            "[a-z]+@[a-z.]+\\.com",
            Mode::Full,
            false,
        );
        assert_eq!(witness(&v), ("a@..com", Side::B));
        let v = cmp("\\d{3}-\\d{4}", "\\d{3}-?\\d{4}", Mode::Full, false);
        assert_eq!(witness(&v), ("0000000", Side::B));
        let v = cmp("a+", "a*", Mode::Full, false);
        assert_eq!(witness(&v), ("", Side::B));
    }

    #[test]
    fn search_mode_and_anchors() {
        assert!(matches!(
            cmp("foo", ".*foo.*", Mode::Full, false),
            Verdict::Differs { .. }
        ));
        assert!(matches!(
            cmp("foo", "(foo)+", Mode::Search, false),
            Verdict::Equivalent { .. }
        ));
        let v = cmp("^foo", "foo", Mode::Search, false);
        assert_eq!(witness(&v), ("afoo", Side::B));
        let e = compare(
            &parse("^a|b").unwrap(),
            &parse("a").unwrap(),
            Mode::Search,
            false,
            10,
        )
        .unwrap_err();
        assert_eq!(e, CompareError::AmbiguousAnchors(Side::A));
    }

    #[test]
    fn subset_mode() {
        assert!(matches!(
            cmp("ab", "a.", Mode::Full, true),
            Verdict::Equivalent { .. }
        ));
        let v = cmp("a.", "ab", Mode::Full, true);
        assert_eq!(witness(&v), ("aa", Side::A));
    }

    #[test]
    fn state_budget() {
        let v = cmp("(a|b)*a(a|b){12}", "(a|b)*a(a|b){11}", Mode::Full, false);
        assert!(matches!(v, Verdict::Differs { .. }));
        let tight = compare(
            &parse("(a|b)*a(a|b){12}").unwrap(),
            &parse("(a|b)*b(a|b){12}").unwrap(),
            Mode::Full,
            false,
            50,
        )
        .unwrap();
        assert!(matches!(tight, Verdict::TooBig { .. }), "{tight:?}");
    }
}
