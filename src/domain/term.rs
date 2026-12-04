//! Términos internados con constructores inteligentes y derivadas de Brzozowski.
use super::charset::CharSet;
use super::syntax::Ast;
use std::collections::HashMap;

pub type Id = u32;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Empty,
    Eps,
    Set(CharSet),
    Cat(Id, Id),
    /// Ordenada, sin repetidos, sin `∅` ni alternativas anidadas y con a lo sumo un `Set`.
    Alt(Vec<Id>),
    Star(Id),
}

pub struct Terms {
    nodes: Vec<Node>,
    index: HashMap<Node, Id>,
    nullable: Vec<bool>,
    deriv: HashMap<(Id, char), Id>,
}

pub const EMPTY: Id = 0;
pub const EPS: Id = 1;

impl Default for Terms {
    fn default() -> Self {
        let mut t = Terms {
            nodes: vec![],
            index: HashMap::new(),
            nullable: vec![],
            deriv: HashMap::new(),
        };
        t.intern(Node::Empty);
        t.intern(Node::Eps);
        t
    }
}

impl Terms {
    /// Cantidad de términos distintos creados.
    pub fn count(&self) -> usize {
        self.nodes.len()
    }
    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }
    pub fn nullable(&self, id: Id) -> bool {
        self.nullable[id as usize]
    }

    fn intern(&mut self, n: Node) -> Id {
        if let Some(&id) = self.index.get(&n) {
            return id;
        }
        let null = match &n {
            Node::Empty | Node::Set(_) => false,
            Node::Eps | Node::Star(_) => true,
            Node::Cat(a, b) => self.nullable(*a) && self.nullable(*b),
            Node::Alt(v) => v.iter().any(|&x| self.nullable(x)),
        };
        let id = self.nodes.len() as Id;
        self.nodes.push(n.clone());
        self.nullable.push(null);
        self.index.insert(n, id);
        id
    }

    pub fn set(&mut self, s: CharSet) -> Id {
        if s.is_empty() {
            EMPTY
        } else {
            self.intern(Node::Set(s))
        }
    }

    pub fn cat(&mut self, a: Id, b: Id) -> Id {
        if a == EMPTY || b == EMPTY {
            return EMPTY;
        }
        if a == EPS {
            return b;
        }
        if b == EPS {
            return a;
        }
        if let Node::Cat(x, y) = *self.node(a) {
            let rest = self.cat(y, b);
            return self.cat(x, rest);
        }
        self.intern(Node::Cat(a, b))
    }

    pub fn alt(&mut self, items: &[Id]) -> Id {
        let mut flat = Vec::new();
        let mut chars = CharSet::empty();
        let mut has_set = false;
        for &x in items {
            match self.node(x) {
                Node::Empty => {}
                Node::Alt(v) => {
                    for &y in v {
                        if let Node::Set(s) = self.node(y) {
                            chars = chars.union(s);
                            has_set = true;
                        } else {
                            flat.push(y);
                        }
                    }
                }
                Node::Set(s) => {
                    chars = chars.union(s);
                    has_set = true;
                }
                _ => flat.push(x),
            }
        }
        if has_set {
            let s = self.set(chars);
            flat.push(s);
        }
        flat.sort_unstable();
        flat.dedup();
        // ε es redundante si otra rama ya es anulable.
        if flat.len() > 1
            && flat.contains(&EPS)
            && flat.iter().any(|&x| x != EPS && self.nullable(x))
        {
            flat.retain(|&x| x != EPS);
        }
        match flat.len() {
            0 => EMPTY,
            1 => flat[0],
            _ => self.intern(Node::Alt(flat)),
        }
    }

    pub fn star(&mut self, a: Id) -> Id {
        match self.node(a) {
            Node::Empty | Node::Eps => EPS,
            Node::Star(_) => a,
            _ => self.intern(Node::Star(a)),
        }
    }

    pub fn from_ast(&mut self, ast: &Ast) -> Id {
        match ast {
            Ast::Eps => EPS,
            Ast::Set(s) => self.set(s.clone()),
            Ast::Cat(v) => {
                let ids: Vec<Id> = v.iter().map(|x| self.from_ast(x)).collect();
                ids.into_iter().rev().fold(EPS, |acc, x| self.cat(x, acc))
            }
            Ast::Alt(v) => {
                let ids: Vec<Id> = v.iter().map(|x| self.from_ast(x)).collect();
                self.alt(&ids)
            }
            Ast::Repeat { inner, min, max } => {
                let r = self.from_ast(inner);
                let tail = match max {
                    None => self.star(r),
                    Some(mx) => (0..(mx - min)).fold(EPS, |acc, _| {
                        let c = self.cat(r, acc);
                        self.alt(&[EPS, c])
                    }),
                };
                (0..*min).fold(tail, |acc, _| self.cat(r, acc))
            }
        }
    }

    /// Todos los conjuntos de caracteres alcanzables desde `id` (para partir el alfabeto).
    pub fn sets(&self, id: Id, out: &mut Vec<CharSet>) {
        let mut stack = vec![id];
        let mut seen = std::collections::HashSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match self.node(x) {
                Node::Set(s) => out.push(s.clone()),
                Node::Cat(a, b) => stack.extend([*a, *b]),
                Node::Alt(v) => stack.extend(v.iter().copied()),
                Node::Star(a) => stack.push(*a),
                Node::Empty | Node::Eps => {}
            }
        }
    }

    /// Derivada de Brzozowski de `id` respecto de `c`.
    pub fn derive(&mut self, id: Id, c: char) -> Id {
        if let Some(&d) = self.deriv.get(&(id, c)) {
            return d;
        }
        let d = match self.node(id).clone() {
            Node::Empty | Node::Eps => EMPTY,
            Node::Set(s) => {
                if s.contains(c as u32) {
                    EPS
                } else {
                    EMPTY
                }
            }
            Node::Cat(a, b) => {
                let da = self.derive(a, c);
                let left = self.cat(da, b);
                if self.nullable(a) {
                    let db = self.derive(b, c);
                    self.alt(&[left, db])
                } else {
                    left
                }
            }
            Node::Alt(v) => {
                let ds: Vec<Id> = v.iter().map(|&x| self.derive(x, c)).collect();
                self.alt(&ds)
            }
            Node::Star(a) => {
                let da = self.derive(a, c);
                self.cat(da, id)
            }
        };
        self.deriv.insert((id, c), d);
        d
    }

    /// Acepta `s` completo (para tests y verificación de testigos).
    pub fn matches(&mut self, id: Id, s: &str) -> bool {
        let mut cur = id;
        for c in s.chars() {
            cur = self.derive(cur, c);
            if cur == EMPTY {
                return false;
            }
        }
        self.nullable(cur)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::syntax::parse;

    fn term(t: &mut Terms, s: &str) -> Id {
        let p = parse(s).unwrap();
        t.from_ast(&p.ast)
    }

    #[test]
    fn smart_constructors_identify_trivial_rewrites() {
        let mut t = Terms::default();
        assert_eq!(term(&mut t, "a|b"), term(&mut t, "b|a"));
        assert_eq!(term(&mut t, "a|b"), term(&mut t, "[ab]"));
        assert_eq!(term(&mut t, "(ab)c"), term(&mut t, "a(bc)"));
        assert_eq!(term(&mut t, "(a*)*"), term(&mut t, "a*"));
        assert_eq!(term(&mut t, "a|a|a"), term(&mut t, "a"));
        assert_eq!(term(&mut t, "a{2}"), term(&mut t, "aa"));
        assert_eq!(term(&mut t, "(a*|)"), term(&mut t, "a*"));
    }

    #[test]
    fn derivatives_match() {
        let mut t = Terms::default();
        let r = term(&mut t, "(ab|a)*c{1,2}");
        for (s, ok) in [
            ("c", true),
            ("abac", true),
            ("abacc", true),
            ("abaccc", false),
            ("b", false),
            ("", false),
        ] {
            assert_eq!(t.matches(r, s), ok, "{s}");
        }
    }
}
