//! What a word is offered: the packs' corrections, and the project's own words, a name it declares
//! in another file and a word its words file lists.

use expect_test::expect;

use super::subject::packs;
use crate::Engine;

#[test]
fn the_project_offers_its_own_words() {
    let mut engine = Engine::with_packs(packs());
    engine.learn(
        "rust",
        "pub struct Kubeflowmesh;\npub fn fix_recieve() {}\n",
    );
    engine.set_words(["Tracewright"]);
    let got: Vec<String> = ["Kubeflowmsh", "tracewrigt", "recieved"]
        .iter()
        .map(|word| format!("{word} -> {}", engine.suggest(word, 5).join(", ")))
        .collect();
    expect![[r#"
        Kubeflowmsh -> Kubeflowmesh
        tracewrigt -> tracewright
        recieved -> received, relieved"#]]
    .assert_eq(&got.join("\n"));
}
