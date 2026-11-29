use super::super::{Bytes, CompiledDict, build};
use crate::Dictionary;

/// Polish's rows and English's shapes: two letters for one (`en` for `ę`), one for two (`ż` for
/// `rz`), a row anchored at the end (`shun$`), one anchored at both ends whose replacement is two
/// words (`^alot$`, `a_lot`), and a name the dictionary holds capitalized (`Rzym`).
const AFF: &str = "SET UTF-8
REP 4
REP en ę
REP ż rz
REP shun$ tion
REP ^alot$ a_lot
";

const DIC: &str = "8
a
bandzie
będzie
lot
nation
nations
rzeka
Rzym
";

fn compiled() -> CompiledDict {
    let built = build(AFF, DIC).unwrap();
    CompiledDict::new(AFF, Bytes::Owned(built.forms), None).unwrap()
}

/// In order: `bendzie` is two edits from `będzie` and one from `bandzie`, and the row's `będzie`
/// comes first, where alone it would have been dropped beside a word one edit away. `żeka` has four
/// letters, so its corrections are within one edit, and `rzeka` is two: the row finds it. `nashun`
/// is three edits from `nation`, past any search, and the row at the end of the word finds it;
/// `nashuns`, the same row not at the end, finds nothing. `alot` is two words, each a word. `żym`
/// is a name, offered as the dictionary holds it.
#[test]
fn a_misspelling_rep_names_is_offered_as_one_edit_and_first_among_as_near() {
    let compiled = compiled();
    let got: Vec<String> = ["bendzie", "żeka", "nashun", "nashuns", "alot", "żym"]
        .iter()
        .map(|word| {
            let mut out = Vec::new();
            compiled.suggest(word, &mut out);
            let out: Vec<String> = out
                .iter()
                .map(|candidate| {
                    let expected = if candidate.expected { " expected" } else { "" };
                    format!("{} {}{expected}", candidate.word, candidate.edits)
                })
                .collect();
            format!("{word}: {}", out.join(", "))
        })
        .collect();
    expect_test::expect![[r#"
        bendzie: będzie 1 expected, bandzie 1
        żeka: rzeka 1 expected
        nashun: nation 1 expected
        nashuns: 
        alot: a lot 1 expected, lot 1
        żym: Rzym 1 expected"#]]
    .assert_eq(&got.join("\n"));
}
