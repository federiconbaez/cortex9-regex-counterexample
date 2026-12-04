//! Resultado de comparar un par, con la forma que se serializa a JSON.
use super::equiv::Verdict;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorTag {
    Error,
}

/// En JSON: `{"result": "error", "error": "..."}`, con la misma forma que un veredicto.
#[derive(Clone, Debug, Serialize)]
pub struct ErrorBody {
    pub result: ErrorTag,
    pub error: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Outcome {
    Verdict(Verdict),
    Error(ErrorBody),
}

#[derive(Clone, Debug, Serialize)]
pub struct PairResult {
    pub origin: String,
    pub a: String,
    pub b: String,
    #[serde(flatten)]
    pub outcome: Outcome,
}
