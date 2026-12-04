//! Fuentes de pares: dos argumentos o un archivo `VIEJA<TAB>NUEVA` por línea.
use crate::ports::{Pair, PairSource, PortError};

pub struct Args {
    pub a: String,
    pub b: String,
}

impl PairSource for Args {
    fn pairs(&self) -> Result<Vec<Pair>, PortError> {
        Ok(vec![Pair {
            origin: "argumentos".into(),
            a: self.a.clone(),
            b: self.b.clone(),
        }])
    }
}

pub struct TsvFile(pub String);

/// Interpreta el contenido; se ignoran las líneas vacías y los comentarios (`#` seguido de espacio o fin de línea),
/// así una regex que empieza con `#`, como `#[0-9a-f]{6}`, sigue siendo un par.
pub fn parse_tsv(name: &str, text: &str) -> Result<Vec<Pair>, PortError> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let t = line.trim_start();
        if t.is_empty() || t == "#" || t.starts_with("# ") {
            continue;
        }
        let Some((a, b)) = line.split_once('\t') else {
            return Err(PortError(format!(
                "{name}:{}: falta el tabulador entre las dos regex",
                i + 1
            )));
        };
        if b.contains('\t') {
            return Err(PortError(format!("{name}:{}: más de un tabulador", i + 1)));
        }
        out.push(Pair {
            origin: format!("{name}:{}", i + 1),
            a: a.to_string(),
            b: b.to_string(),
        });
    }
    Ok(out)
}

impl PairSource for TsvFile {
    fn pairs(&self) -> Result<Vec<Pair>, PortError> {
        let text = if self.0 == "-" {
            std::io::read_to_string(std::io::stdin())
                .map_err(|e| PortError(format!("stdin: {e}")))?
        } else {
            std::fs::read_to_string(&self.0).map_err(|e| PortError(format!("{}: {e}", self.0)))?
        };
        parse_tsv(&self.0, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_lines_comments_and_errors() {
        let p = parse_tsv("f", "# viejo\tnuevo\n\na+\taa*\r\n#[0-9]{3}\t#\\d{3}\n").unwrap();
        assert_eq!(
            p[0],
            Pair {
                origin: "f:3".into(),
                a: "a+".into(),
                b: "aa*".into()
            }
        );
        assert_eq!(p[1].a, "#[0-9]{3}");
        assert_eq!(p.len(), 2);
        assert!(parse_tsv("f", "a+ aa*").unwrap_err().0.contains("f:1"));
    }
}
