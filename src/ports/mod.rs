//! Puertos: de dónde salen los pares y cómo se informan.
use crate::domain::result::PairResult;
use std::fmt;

#[derive(Debug)]
pub struct PortError(pub String);

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PortError {}

/// Un par a comparar y dónde estaba (para los mensajes).
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub origin: String,
    pub a: String,
    pub b: String,
}

pub trait PairSource {
    fn pairs(&self) -> Result<Vec<Pair>, PortError>;
}

pub trait Reporter {
    fn report(&self, results: &[PairResult]) -> String;
}
