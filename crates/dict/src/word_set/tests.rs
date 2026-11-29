use super::WordSet;
use crate::compiled::Bytes;

#[test]
fn a_word_is_in_the_set_in_any_case_and_an_entry_in_capitals_only_in_capitals() {
    let set = WordSet::new(Bytes::Owned(
        WordSet::compile(["kubectl", "PostgreSQL", "INOUT", "SHA256"]).unwrap(),
    ))
    .unwrap();
    let got: Vec<String> = [
        "kubectl",
        "Kubectl",
        "KUBECTL",
        "postgresql",
        "PostgreSQL",
        "INOUT",
        "inout",
        "Inout",
        "SHA256",
        "sha256",
        "kube",
    ]
    .map(|word| format!("{word} {}", set.accepts(word)))
    .to_vec();
    expect_test::expect![[r#"
        kubectl true
        Kubectl true
        KUBECTL true
        postgresql true
        PostgreSQL true
        INOUT true
        inout false
        Inout false
        SHA256 true
        sha256 false
        kube false"#]]
    .assert_eq(&got.join("\n"));
}
