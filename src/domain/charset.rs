//! Conjuntos de caracteres como rangos disjuntos y ordenados de puntos de código.
pub const MAX: u32 = 0x10FFFF;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CharSet(Vec<(u32, u32)>);

impl CharSet {
    pub fn empty() -> Self {
        CharSet(vec![])
    }
    pub fn all() -> Self {
        CharSet(vec![(0, MAX)])
    }
    pub fn single(c: char) -> Self {
        CharSet(vec![(c as u32, c as u32)])
    }
    pub fn range(a: u32, b: u32) -> Self {
        CharSet::from_ranges(vec![(a.min(b), a.max(b))])
    }
    pub fn from_ranges(mut v: Vec<(u32, u32)>) -> Self {
        v.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(v.len());
        for (a, b) in v {
            match out.last_mut() {
                Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        CharSet(out)
    }
    pub fn ranges(&self) -> &[(u32, u32)] {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn contains(&self, c: u32) -> bool {
        self.0
            .binary_search_by(|&(a, b)| {
                if c < a {
                    std::cmp::Ordering::Greater
                } else if c > b {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }
    pub fn union(&self, o: &CharSet) -> CharSet {
        CharSet::from_ranges(self.0.iter().chain(o.0.iter()).copied().collect())
    }
    pub fn complement(&self) -> CharSet {
        let mut out = Vec::new();
        let mut next = 0u32;
        for &(a, b) in &self.0 {
            if a > next {
                out.push((next, a - 1));
            }
            next = b.saturating_add(1);
        }
        if next <= MAX && self.0.last().is_none_or(|l| l.1 < MAX) {
            out.push((next, MAX));
        }
        CharSet(out)
    }
}

/// Clases ASCII de `\d`, `\w` y `\s`.
pub fn digit() -> CharSet {
    CharSet::range('0' as u32, '9' as u32)
}
pub fn word() -> CharSet {
    CharSet::from_ranges(vec![
        ('0' as u32, '9' as u32),
        ('A' as u32, 'Z' as u32),
        ('_' as u32, '_' as u32),
        ('a' as u32, 'z' as u32),
    ])
}
pub fn space() -> CharSet {
    CharSet::from_ranges(vec![(9, 13), (32, 32)])
}
/// `.`: todo menos `\n`.
pub fn dot() -> CharSet {
    CharSet::single('\n').complement()
}

/// Parte el alfabeto en clases donde todos los conjuntos dados tienen pertenencia constante.
/// Devuelve un representante legible por clase, en orden de preferencia.
pub fn minterm_representatives(sets: &[CharSet]) -> Vec<char> {
    let mut cuts: Vec<u32> = vec![0, MAX + 1];
    for s in sets {
        for &(a, b) in s.ranges() {
            cuts.push(a);
            cuts.push(b + 1);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    // Intervalos elementales; los que comparten firma de pertenencia forman una clase.
    let mut classes: std::collections::BTreeMap<Vec<bool>, Vec<(u32, u32)>> = Default::default();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1] - 1);
        let sig: Vec<bool> = sets.iter().map(|s| s.contains(a)).collect();
        classes.entry(sig).or_default().push((a, b));
    }
    let mut reps: Vec<char> = classes.values().filter_map(|rs| pick(rs)).collect();
    reps.sort_by_key(|&c| (rank(c), c));
    reps
}

fn rank(c: char) -> u8 {
    match c {
        'a'..='z' => 0,
        'A'..='Z' => 1,
        '0'..='9' => 2,
        '!'..='~' => 3,
        ' ' => 4,
        _ if !c.is_control() => 5,
        _ => 6,
    }
}

fn pick(ranges: &[(u32, u32)]) -> Option<char> {
    let preferred = [('a', 'z'), ('A', 'Z'), ('0', '9'), ('!', '~'), (' ', ' ')];
    for (lo, hi) in preferred {
        for &(a, b) in ranges {
            let (x, y) = (a.max(lo as u32), b.min(hi as u32));
            if x <= y {
                return char::from_u32(x);
            }
        }
    }
    // Primer punto de código válido (los sustitutos 0xD800–0xDFFF no son caracteres).
    ranges
        .iter()
        .find_map(|&(a, b)| (a..=b.min(a + 0x900)).find_map(char::from_u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_complements() {
        let s = CharSet::from_ranges(vec![(5, 9), (1, 3), (4, 4), (20, 30)]);
        assert_eq!(s.ranges(), &[(1, 9), (20, 30)]);
        assert_eq!(s.complement().complement(), s);
        assert_eq!(CharSet::all().complement(), CharSet::empty());
        assert!(dot().contains('a' as u32) && !dot().contains('\n' as u32));
    }

    #[test]
    fn minterms_prefer_readable_representatives() {
        let reps = minterm_representatives(&[digit(), CharSet::single('x')]);
        assert_eq!(reps.len(), 3);
        assert_eq!(reps[0], 'a');
        assert!(reps.contains(&'x') && reps.contains(&'0'));
    }
}
