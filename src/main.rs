use clap::Parser;
use regex_counterexample::adapters::report::{Json, Text};
use regex_counterexample::adapters::source::{Args, TsvFile};
use regex_counterexample::app::{check, exit_code, Options};
use regex_counterexample::domain::equiv::Mode;
use regex_counterexample::ports::{PairSource, Reporter};
use std::process::ExitCode;

/// Prueba que dos regex aceptan lo mismo o devuelve el string más corto que las distingue.
///
/// Ejemplos:
///   rxeq '\d{3}-\d{4}' '\d{3}-?\d{4}'
///   rxeq --search 'ERROR|FATAL' '(ERROR|FATAL)+'
///   rxeq --subset '[a-z]+' '\w+'
///   rxeq --pairs regex-refactor.tsv      # gate de CI: sale con 2 si algún par cambió
#[derive(Parser)]
#[command(version, verbatim_doc_comment)]
struct Cli {
    /// Regex A (la vieja)
    #[arg(required_unless_present = "pairs")]
    a: Option<String>,
    /// Regex B (la nueva)
    #[arg(required_unless_present = "pairs")]
    b: Option<String>,
    /// Archivo con un par por línea: VIEJA<TAB>NUEVA ("-" para stdin)
    #[arg(long, conflicts_with_all = ["a", "b"])]
    pairs: Option<String>,
    /// Comparar como búsqueda en cualquier parte del texto, no como coincidencia completa
    #[arg(long)]
    search: bool,
    /// Verificar solo que todo lo que acepta A también lo acepte B
    #[arg(long)]
    subset: bool,
    /// Límite de pares de estados a explorar
    #[arg(long, default_value_t = 1_000_000)]
    max_states: usize,
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let source: Box<dyn PairSource> = match &cli.pairs {
        Some(f) => Box::new(TsvFile(f.clone())),
        None => Box::new(Args {
            a: cli.a.clone().unwrap_or_default(),
            b: cli.b.clone().unwrap_or_default(),
        }),
    };
    let pairs = match source.pairs() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let opt = Options {
        mode: if cli.search { Mode::Search } else { Mode::Full },
        subset: cli.subset,
        max_states: cli.max_states,
    };
    let results = check(&pairs, opt);
    let reporter: Box<dyn Reporter> = if cli.json {
        Box::new(Json)
    } else {
        Box::new(Text { subset: cli.subset })
    };
    print!("{}", reporter.report(&results));
    ExitCode::from(exit_code(&results))
}
