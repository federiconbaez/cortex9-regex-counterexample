//! Parser de la sintaxis de regex soportada → AST. Rechaza lo que no es lenguaje regular.
use super::charset::{digit, dot, space, word, CharSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Ast {
    Eps,
    Set(CharSet),
    Cat(Vec<Ast>),
    Alt(Vec<Ast>),
    Repeat {
        inner: Box<Ast>,
        min: u32,
        max: Option<u32>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub ast: Ast,
    pub anchored_start: bool,
    pub anchored_end: bool,
    /// La alternativa de primer nivel tiene más de una rama.
    pub top_level_alt: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxError {
    /// Posición en caracteres.
    pub pos: usize,
    pub msg: String,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "posición {}: {}", self.pos, self.msg)
    }
}

/// Límite para `{m,n}`: la repetición se expande, así que valores enormes no tienen sentido.
pub const MAX_REPEAT: u32 = 1000;

struct P {
    s: Vec<char>,
    i: usize,
    depth: usize,
}

type R<T> = Result<T, SyntaxError>;

impl P {
    fn err<T>(&self, msg: impl Into<String>) -> R<T> {
        Err(SyntaxError {
            pos: self.i,
            msg: msg.into(),
        })
    }
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn peek_at(&self, k: usize) -> Option<char> {
        self.s.get(self.i + k).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn alt(&mut self) -> R<Ast> {
        let mut branches = vec![self.cat()?];
        while self.eat('|') {
            branches.push(self.cat()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().expect("una rama")
        } else {
            Ast::Alt(branches)
        })
    }

    fn cat(&mut self) -> R<Ast> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.quantifiers(atom)?);
        }
        Ok(match items.len() {
            0 => Ast::Eps,
            1 => items.pop().expect("un elemento"),
            _ => Ast::Cat(items),
        })
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if self.i == start {
            return None;
        }
        self.s[start..self.i]
            .iter()
            .collect::<String>()
            .parse()
            .ok()
    }

    fn quantifiers(&mut self, mut atom: Ast) -> R<Ast> {
        loop {
            let (min, max) = match self.peek() {
                Some('*') => (0, None),
                Some('+') => (1, None),
                Some('?') => (0, Some(1)),
                Some('{') => {
                    let save = self.i;
                    self.i += 1;
                    let Some(m) = self.number() else {
                        self.i = save;
                        return self.err("'{' sin repetición válida (escapalo como \\{)");
                    };
                    let max = if self.eat(',') {
                        self.number()
                    } else {
                        Some(m)
                    };
                    if !self.eat('}') {
                        self.i = save;
                        return self.err("repetición sin cerrar");
                    }
                    if max.is_some_and(|x| x < m) {
                        return self
                            .err(format!("repetición {{{m},{}}} invertida", max.unwrap_or(0)));
                    }
                    if m > MAX_REPEAT || max.is_some_and(|x| x > MAX_REPEAT) {
                        return self.err(format!("repetición mayor que {MAX_REPEAT}"));
                    }
                    self.i -= 1;
                    (m, max)
                }
                _ => return Ok(atom),
            };
            self.i += 1;
            if self.eat('+') {
                return self.err("cuantificador posesivo: cambia el lenguaje y no está soportado");
            }
            self.eat('?'); // lazy: mismo lenguaje
            atom = Ast::Repeat {
                inner: Box::new(atom),
                min,
                max,
            };
        }
    }

    fn atom(&mut self) -> R<Ast> {
        let c = self.peek().expect("hay carácter");
        match c {
            '(' => {
                self.i += 1;
                if self.eat('?') {
                    match self.peek() {
                        Some(':') => self.i += 1,
                        Some('P') if self.peek_at(1) == Some('<') => self.group_name(2)?,
                        Some('<') if !matches!(self.peek_at(1), Some('=') | Some('!')) => {
                            self.group_name(1)?
                        }
                        Some('=') | Some('!') | Some('<') => {
                            return self.err("lookaround: no es un lenguaje regular soportado")
                        }
                        _ => return self.err("flags en línea (?i), (?m)…: no soportados"),
                    }
                }
                self.depth += 1;
                let inner = self.alt()?;
                self.depth -= 1;
                if !self.eat(')') {
                    return self.err("falta ')'");
                }
                Ok(inner)
            }
            ')' => self.err("')' sin abrir"),
            '[' => self.class(),
            '.' => {
                self.i += 1;
                Ok(Ast::Set(dot()))
            }
            '*' | '+' | '?' | '{' => self.err("cuantificador sin nada que repetir"),
            '^' | '$' => self.err("ancla fuera de los extremos del patrón: no soportada"),
            '\\' => {
                self.i += 1;
                let set = self.escape(false)?;
                Ok(Ast::Set(set))
            }
            _ => {
                self.i += 1;
                Ok(Ast::Set(CharSet::single(c)))
            }
        }
    }

    fn group_name(&mut self, skip: usize) -> R<()> {
        self.i += skip;
        while let Some(c) = self.peek() {
            self.i += 1;
            if c == '>' {
                return Ok(());
            }
            if !(c.is_alphanumeric() || c == '_') {
                return self.err("nombre de grupo inválido");
            }
        }
        self.err("nombre de grupo sin cerrar")
    }

    fn hex(&mut self, digits: Option<usize>) -> R<CharSet> {
        let braced = digits.is_none() || self.peek() == Some('{');
        let mut s = String::new();
        if braced {
            if !self.eat('{') {
                return self.err("se esperaba '{'");
            }
            while let Some(c) = self.peek() {
                self.i += 1;
                if c == '}' {
                    break;
                }
                s.push(c);
            }
        } else {
            for _ in 0..digits.expect("cantidad fija") {
                match self.peek() {
                    Some(c) => {
                        s.push(c);
                        self.i += 1;
                    }
                    None => return self.err("escape hexadecimal incompleto"),
                }
            }
        }
        match u32::from_str_radix(&s, 16).ok().and_then(char::from_u32) {
            Some(c) => Ok(CharSet::single(c)),
            None => self.err(format!("escape hexadecimal inválido: {s}")),
        }
    }

    /// Escape tras `\`. Dentro de una clase no se admiten anclas.
    fn escape(&mut self, in_class: bool) -> R<CharSet> {
        let Some(c) = self.peek() else {
            return self.err("'\\' al final");
        };
        self.i += 1;
        Ok(match c {
            'd' => digit(),
            'D' => digit().complement(),
            'w' => word(),
            'W' => word().complement(),
            's' => space(),
            'S' => space().complement(),
            'n' => CharSet::single('\n'),
            't' => CharSet::single('\t'),
            'r' => CharSet::single('\r'),
            'f' => CharSet::single('\u{c}'),
            'v' => CharSet::single('\u{b}'),
            '0' => CharSet::single('\0'),
            'x' => return self.hex(Some(2)),
            'u' => return self.hex(Some(4)),
            '1'..='9' => {
                self.i -= 2;
                return self.err("backreference: no es un lenguaje regular");
            }
            'b' | 'B' | 'A' | 'z' | 'Z' if !in_class => {
                self.i -= 2;
                return self.err(format!(
                    "\\{c}: ancla o borde de palabra fuera de los extremos, no soportado"
                ));
            }
            'p' | 'P' => {
                self.i -= 2;
                return self.err("clases Unicode \\p{…}: no soportadas");
            }
            _ if c.is_ascii_punctuation() || c == ' ' => CharSet::single(c),
            _ => {
                self.i -= 2;
                return self.err(format!("escape desconocido \\{c}"));
            }
        })
    }

    fn class(&mut self) -> R<Ast> {
        self.i += 1;
        let negated = self.eat('^');
        let mut set = CharSet::empty();
        let mut first = true;
        loop {
            let Some(c) = self.peek() else {
                return self.err("falta ']'");
            };
            if c == ']' && !first {
                self.i += 1;
                break;
            }
            first = false;
            if c == '[' {
                return self.err(
                    "clases anidadas o POSIX dentro de [...]: no soportadas (escapá como \\[)",
                );
            }
            if (c == '&' && self.peek_at(1) == Some('&'))
                || (c == '~' && self.peek_at(1) == Some('~'))
                || (c == '-' && self.peek_at(1) == Some('-'))
            {
                return self.err("operaciones entre clases (&&, ~~, --): no soportadas");
            }
            let lo = self.class_item()?;
            if self.peek() == Some('-') && self.peek_at(1).is_some_and(|n| n != ']') {
                self.i += 1;
                let hi = self.class_item()?;
                let (Some(a), Some(b)) = (single(&lo), single(&hi)) else {
                    return self.err("rango con una clase en un extremo");
                };
                if a > b {
                    return self.err("rango invertido");
                }
                set = set.union(&CharSet::range(a, b));
            } else {
                set = set.union(&lo);
            }
        }
        Ok(Ast::Set(if negated { set.complement() } else { set }))
    }

    fn class_item(&mut self) -> R<CharSet> {
        let c = self.peek().expect("hay carácter");
        self.i += 1;
        if c == '\\' {
            self.escape(true)
        } else {
            Ok(CharSet::single(c))
        }
    }
}

fn single(s: &CharSet) -> Option<u32> {
    match s.ranges() {
        [(a, b)] if a == b => Some(*a),
        _ => None,
    }
}

pub fn parse(src: &str) -> Result<Pattern, SyntaxError> {
    let mut chars: Vec<char> = src.chars().collect();
    let mut anchored_start = false;
    let mut anchored_end = false;
    let mut offset = 0;
    if chars.first() == Some(&'^') {
        chars.remove(0);
        anchored_start = true;
        offset = 1;
    } else if chars.starts_with(&['\\', 'A']) {
        chars.drain(..2);
        anchored_start = true;
        offset = 2;
    }
    let escaped_at =
        |v: &[char], i: usize| v[..i].iter().rev().take_while(|&&c| c == '\\').count() % 2 == 1;
    if chars.last() == Some(&'$') && !escaped_at(&chars, chars.len() - 1) {
        chars.pop();
        anchored_end = true;
    } else if chars.len() >= 2
        && chars.ends_with(&['\\', 'z'])
        && !escaped_at(&chars, chars.len() - 2)
    {
        chars.truncate(chars.len() - 2);
        anchored_end = true;
    }
    let mut p = P {
        s: chars,
        i: 0,
        depth: 0,
    };
    let ast = p.alt().map_err(|e| SyntaxError {
        pos: e.pos + offset,
        msg: e.msg,
    })?;
    if p.i < p.s.len() {
        return Err(SyntaxError {
            pos: p.i + offset,
            msg: "')' sin abrir".into(),
        });
    }
    debug_assert_eq!(p.depth, 0);
    let top_level_alt = matches!(ast, Ast::Alt(_));
    Ok(Pattern {
        ast,
        anchored_start,
        anchored_end,
        top_level_alt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(s: &str) -> Ast {
        parse(s).unwrap().ast
    }

    #[test]
    fn parses_core_syntax() {
        assert_eq!(
            set("ab"),
            Ast::Cat(vec![
                Ast::Set(CharSet::single('a')),
                Ast::Set(CharSet::single('b'))
            ])
        );
        assert!(matches!(set("a|b|"), Ast::Alt(v) if v.len() == 3 && v[2] == Ast::Eps));
        assert!(matches!(
            set("a{2,5}?"),
            Ast::Repeat {
                min: 2,
                max: Some(5),
                ..
            }
        ));
        assert!(matches!(
            set("(?:ab)+"),
            Ast::Repeat {
                min: 1,
                max: None,
                ..
            }
        ));
        assert!(matches!(
            set("(?P<y>\\d{4})"),
            Ast::Repeat {
                min: 4,
                max: Some(4),
                ..
            }
        ));
        assert_eq!(set("[^\\d]"), Ast::Set(digit().complement()));
        assert_eq!(
            set("[a-c-]"),
            Ast::Set(CharSet::from_ranges(vec![(97, 99), (45, 45)]))
        );
        assert_eq!(
            set("[]a]"),
            Ast::Set(CharSet::from_ranges(vec![(93, 93), (97, 97)]))
        );
        assert_eq!(
            set("\\x41\\u{1F600}"),
            Ast::Cat(vec![
                Ast::Set(CharSet::single('A')),
                Ast::Set(CharSet::single('😀'))
            ])
        );
        let p = parse("^a+\\$$").unwrap();
        assert!(p.anchored_start && p.anchored_end);
        assert!(!parse("a\\$").unwrap().anchored_end);
    }

    #[test]
    fn rejects_non_regular_and_unsupported() {
        for (src, needle) in [
            ("(a)\\1", "backreference"),
            ("a(?=b)", "lookaround"),
            ("(?<!a)b", "lookaround"),
            ("(?i)a", "flags"),
            ("a*+", "posesivo"),
            ("a^b", "ancla"),
            ("a{3,2}", "invertida"),
            ("a{1001}", "mayor"),
            ("(a", "falta ')'"),
            ("a)", "sin abrir"),
            ("*a", "nada que repetir"),
            ("[a", "falta ']'"),
            ("[[:alpha:]]", "anidadas"),
            ("\\q", "desconocido"),
        ] {
            let e = parse(src).unwrap_err();
            assert!(e.msg.contains(needle), "{src}: {e}");
        }
        assert!(
            parse(r"ab\\1").is_ok(),
            "barra escapada seguida de 1 es literal"
        );
        assert_eq!(
            parse(r"(a)\1").unwrap_err().pos,
            3,
            "la posición apunta a la barra"
        );
    }
}
