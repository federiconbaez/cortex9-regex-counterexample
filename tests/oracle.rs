//! 200 pares contra un oráculo de fuerza bruta (crate `regex`) sobre el alfabeto {a, b, c}, que cubre todas
//! las clases de caracteres que usa el generador ({a}, {b} y el resto). Se comparan todos los strings de hasta 6.
use regex::Regex;
use regex_counterexample::domain::equiv::{compare, Mode, Verdict};
use regex_counterexample::domain::syntax::parse;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[derive(Clone)]
enum E {
    Lit(char),
    Class(&'static str),
    Cat(Box<E>, Box<E>),
    Alt(Box<E>, Box<E>),
    Rep(Box<E>, &'static str),
}

fn show(e: &E) -> String {
    match e {
        E::Lit(c) => c.to_string(),
        E::Class(s) => s.to_string(),
        E::Cat(a, b) => format!("{}{}", show(a), show(b)),
        E::Alt(a, b) => format!("(?:{}|{})", show(a), show(b)),
        E::Rep(a, q) => format!("(?:{}){q}", show(a)),
    }
}

const QS: [&str; 6] = ["*", "+", "?", "{2}", "{1,3}", "{0,2}"];

fn gen(r: &mut Rng, depth: u32) -> E {
    if depth == 0 || r.below(10) < 3 {
        return match r.below(5) {
            0 | 1 => E::Lit('a'),
            2 => E::Lit('b'),
            3 => E::Class("[ab]"),
            _ => E::Class("[^a]"),
        };
    }
    match r.below(3) {
        0 => E::Cat(Box::new(gen(r, depth - 1)), Box::new(gen(r, depth - 1))),
        1 => E::Alt(Box::new(gen(r, depth - 1)), Box::new(gen(r, depth - 1))),
        _ => E::Rep(
            Box::new(gen(r, depth - 1)),
            QS[r.below(QS.len() as u64) as usize],
        ),
    }
}

/// Cambia un nodo al azar: suele cambiar el lenguaje, no siempre.
fn mutate(e: &E, r: &mut Rng) -> E {
    match e {
        E::Lit(c) => E::Lit(if *c == 'a' { 'b' } else { 'a' }),
        E::Class(_) => E::Lit('a'),
        E::Cat(a, b) => {
            if r.below(2) == 0 {
                E::Cat(Box::new(mutate(a, r)), b.clone())
            } else {
                E::Cat(a.clone(), Box::new(mutate(b, r)))
            }
        }
        E::Alt(a, b) => match r.below(3) {
            0 => (**a).clone(),
            1 => E::Alt(Box::new(mutate(a, r)), b.clone()),
            _ => E::Alt(a.clone(), Box::new(mutate(b, r))),
        },
        E::Rep(a, q) => {
            if r.below(2) == 0 {
                E::Rep(
                    a.clone(),
                    QS[(QS.iter().position(|x| x == q).unwrap() + 1) % QS.len()],
                )
            } else {
                E::Rep(Box::new(mutate(a, r)), q)
            }
        }
    }
}

/// Reescrituras que conservan el lenguaje.
fn rewrite(e: &E, r: &mut Rng) -> String {
    let s = show(e);
    match (e, r.below(4)) {
        (E::Alt(a, b), _) => format!("(?:{}|{})", show(b), show(a)),
        (E::Rep(a, "*"), 0) => format!("(?:(?:{})*)*", show(a)),
        (E::Rep(a, "*"), _) => format!("(?:|(?:{0})+)", show(a)),
        (E::Rep(a, "+"), _) => format!("(?:{0})(?:{0})*", show(a)),
        (E::Rep(a, "?"), _) => format!("(?:|{})", show(a)),
        (E::Rep(a, "{2}"), _) => format!("(?:{0})(?:{0})", show(a)),
        (E::Rep(a, "{1,3}"), _) => format!("(?:{0})(?:{0})?(?:{0})?", show(a)),
        (E::Cat(a, b), 0) => format!("(?:{})(?:{})", show(a), show(b)),
        (E::Cat(a, b), _) => match &**b {
            // Distributiva: a(x|y) = ax|ay.
            E::Alt(x, y) => format!("(?:{0}{1}|{0}{2})", show(a), show(x), show(y)),
            _ => format!("(?:{})(?:{})", show(a), show(b)),
        },
        _ => format!("(?:{s})|(?:{s})"),
    }
}

fn strings(max_len: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..max_len {
        layer = layer
            .iter()
            .flat_map(|s| ['a', 'b', 'c'].map(|c| format!("{s}{c}")))
            .collect();
        out.extend(layer.iter().cloned());
    }
    out
}

#[test]
fn two_hundred_pairs_against_brute_force() {
    let mut r = Rng(42);
    let all = strings(6);
    let mut pairs: Vec<(String, String)> = Vec::new();
    for i in 0..200 {
        let e = gen(&mut r, 4);
        let other = match i % 10 {
            0..=2 => show(&gen(&mut r, 4)),
            3..=6 => show(&mutate(&e, &mut r)),
            _ => rewrite(&e, &mut r),
        };
        pairs.push((show(&e), other));
    }
    let (mut eq, mut diff) = (0, 0);
    for (a, b) in &pairs {
        let ra = Regex::new(&format!("^(?:{a})$")).unwrap();
        let rb = Regex::new(&format!("^(?:{b})$")).unwrap();
        let v = compare(
            &parse(a).unwrap(),
            &parse(b).unwrap(),
            Mode::Full,
            false,
            1_000_000,
        )
        .unwrap();
        match v {
            Verdict::Equivalent { .. } => {
                eq += 1;
                if let Some(s) = all.iter().find(|s| ra.is_match(s) != rb.is_match(s)) {
                    panic!("{a} vs {b}: rxeq dice equivalentes pero {s:?} los distingue");
                }
            }
            Verdict::Differs { witness, .. } => {
                diff += 1;
                assert_ne!(
                    ra.is_match(&witness),
                    rb.is_match(&witness),
                    "{a} vs {b}: el testigo {witness:?} no distingue"
                );
                let n = witness.chars().count();
                if let Some(s) = all
                    .iter()
                    .filter(|s| s.chars().count() < n)
                    .find(|s| ra.is_match(s) != rb.is_match(s))
                {
                    panic!("{a} vs {b}: testigo {witness:?} no es mínimo, {s:?} es más corto");
                }
            }
            Verdict::TooBig { .. } => panic!("{a} vs {b}: demasiados estados"),
        }
    }
    eprintln!("equivalentes {eq}, distintos {diff}");
    assert!(
        eq >= 40 && diff >= 100,
        "mezcla poco variada: {eq} / {diff}"
    );
}
