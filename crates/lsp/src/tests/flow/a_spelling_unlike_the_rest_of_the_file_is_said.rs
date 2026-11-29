//! A word spelled the way the file spells fewer, with both Englishes on as they are by default:
//! said, with the file's way as its fix, and quiet once a directive lists it, since a listed
//! spelling is meant.

use expect_test::expect;
use serde_json::{Value, json};

use crate::tests::{Fixture, zed_client};

#[tokio::test(start_paused = true)]
async fn said_with_the_files_way_and_quiet_once_listed() {
    let text = "The colour of the centre, the behaviour of the center.\n";
    let mut server = Fixture::new(&[("notes.md", text)]);
    server.initialize(zed_client()).await;
    server.initialized().await;
    server.open("notes.md").await;
    server.after_quiet().await;
    let messages = |server: &Fixture| -> Vec<String> {
        server
            .published("notes.md")
            .expect("published when quiet")
            .iter()
            .filter_map(|d| d["message"].as_str().map(str::to_owned))
            .collect()
    };
    let said = messages(&server);
    let actions = server
        .actions(
            "notes.md",
            json!({ "start": { "line": 0, "character": 49 }, "end": { "line": 0, "character": 49 } }),
        )
        .await;
    let titles: Vec<String> = actions
        .iter()
        .map(|action: &Value| {
            let preferred = if action["isPreferred"] == json!(true) {
                " (preferred)"
            } else {
                ""
            };
            format!("{}{preferred}", action["title"].as_str().unwrap_or("?"))
        })
        .collect();
    expect![[r#"
        `center` is spelled unlike most of this file, which writes `centre`
        --
        Change to `centre` (preferred)
        Add `center` to the project's words
        Add `center` to your words
        Ignore `center` in this file
        Ignore this line"#]]
    .assert_eq(&format!("{}\n--\n{}", said.join("\n"), titles.join("\n")));

    let uri = server.uri("notes.md");
    server
        .notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri, "version": 2 },
                "contentChanges": [{ "text": format!("{text}<!-- orthra: ignore center -->\n") }],
            }),
        )
        .await;
    server.after_quiet().await;
    assert_eq!(messages(&server), Vec::<String>::new());
}
