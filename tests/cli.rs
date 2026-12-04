//! Punta a punta sobre el binario: códigos de salida, JSON, inclusión y archivo de pares.
use std::io::Write;
use std::process::{Command, Stdio};

fn rxeq(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rxeq"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn exit_codes() {
    assert_eq!(rxeq(&["(a|b)*", "(a*b*)*"]).0, 0);
    assert_eq!(rxeq(&["a+", "a*"]).0, 2);
    assert_eq!(rxeq(&["(a)\\1", "a"]).0, 1);
    assert_eq!(rxeq(&["--subset", "[a-z]+", "\\w+"]).0, 0);
    assert_eq!(rxeq(&["--subset", "\\w+", "[a-z]+"]).0, 2);
    assert_eq!(
        rxeq(&["--max-states", "20", "(a|b)*a(a|b){10}", "(a|b)*b(a|b){10}"]).0,
        3
    );
    assert_eq!(rxeq(&["--search", "^a|b", "a"]).0, 1);
}

#[test]
fn json_witness() {
    let (code, out) = rxeq(&["--json", "\\d{3}-\\d{4}", "\\d{3}-?\\d{4}"]);
    assert_eq!(code, 2);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["result"], "differs");
    assert_eq!(v[0]["witness"], "0000000");
    assert_eq!(v[0]["accepted_by"], "b");
}

#[test]
fn pairs_file_matches_golden() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let out = Command::new(env!("CARGO_BIN_EXE_rxeq"))
        .current_dir(dir)
        .args(["--pairs", "examples/refactors.tsv"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let golden = std::fs::read_to_string(format!("{dir}/examples/refactors.out")).unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), golden);
}

#[test]
fn pairs_from_stdin() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rxeq"))
        .args(["--pairs", "-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"a{2}\taa\nab\ta(\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v[0]["result"], "equivalent");
    assert_eq!(v[1]["result"], "error");
    assert!(v[1]["error"].as_str().unwrap().contains("falta ')'"));
}
