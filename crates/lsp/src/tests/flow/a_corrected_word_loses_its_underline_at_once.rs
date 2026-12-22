//! A finding goes as soon as its word is changed, before the buffer is quiet, and nothing else is
//! said until it is.

use expect_test::expect;
use serde_json::{Value, json};

use crate::tests::{Fixture, zed_client};

const TEXT: &str = "// We recieve teh mail.\nfn main() {}\n";

async fn opened() -> Fixture {
    let mut server = Fixture::new(&[("main.rs", TEXT)]);
    server.initialize(zed_client()).await;
    server.initialized().await;
    server.open("main.rs").await;
    server
}

/// `characters` of the first line replaced by `text`, as version `version`.
async fn change(server: &mut Fixture, version: i32, characters: [u32; 2], text: &str) {
    let uri = server.uri("main.rs");
    let at = |character: u32| json!({ "line": 0, "character": character });
    server
        .notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [
                    { "range": { "start": at(characters[0]), "end": at(characters[1]) }, "text": text },
                ],
            }),
        )
        .await;
}

/// Each publication after the first `seen`, drawn under `text`.
fn since(server: &Fixture, seen: usize, text: &str) -> String {
    let publications: Vec<Vec<Value>> = server.publications("main.rs");
    publications[seen..]
        .iter()
        .map(|published| format!("published:\n{}", server.render(text, published)))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_fix_applied_takes_its_finding_and_moves_the_rest() {
    let mut server = opened().await;
    let seen = server.publications("main.rs").len();
    change(&mut server, 2, [6, 13], "receive all").await;
    let text = TEXT.replace("recieve", "receive all");
    expect![[r#"
        published:
        > // We receive all teh mail.
                            ^^^ known-typo 2: `teh` is a misspelling of `the`
        > fn main() {}
    "#]]
    .assert_eq(&since(&server, seen, &text));
}

/// The word being typed is no finding until the typing stops, even where one was.
#[tokio::test(start_paused = true)]
async fn a_word_half_typed_is_told_only_when_quiet() {
    let mut server = opened().await;
    let seen = server.publications("main.rs").len();
    change(&mut server, 2, [14, 17], "definat").await;
    let text = TEXT.replace("teh", "definat");
    let at_once = since(&server, seen, &text);
    server.after_quiet().await;
    let quiet = since(&server, seen + 1, &text);
    expect![[r#"
        published:
        > // We recieve definat mail.
                ^^^^^^^ known-typo 2: `recieve` is a misspelling of `receive`
        > fn main() {}
        -- quiet
        published:
        > // We recieve definat mail.
                ^^^^^^^ known-typo 2: `recieve` is a misspelling of `receive`
                        ^^^^^^^ known-typo 2: `definat` is a misspelling of `defiant`
        > fn main() {}
    "#]]
    .assert_eq(&format!("{at_once}-- quiet\n{quiet}"));
}

/// The line is code now, and neither word is a finding in it. No edit reached them, so they wait:
/// the slashes may be about to be typed again.
#[tokio::test(start_paused = true)]
async fn findings_an_edit_did_not_reach_wait_for_quiet() {
    let mut server = opened().await;
    let seen = server.publications("main.rs").len();
    change(&mut server, 2, [0, 2], "").await;
    let text = TEXT.replacen("//", "", 1);
    let at_once = since(&server, seen, &text);
    server.after_quiet().await;
    let quiet = since(&server, seen, &text);
    expect![[r#"
        -- quiet
        published:
        >  We recieve teh mail.
        > fn main() {}
    "#]]
    .assert_eq(&format!("{at_once}-- quiet\n{quiet}"));
}
