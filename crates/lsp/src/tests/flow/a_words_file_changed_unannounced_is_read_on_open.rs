//! A words file that changed while the client's watcher said nothing, as Zed's drops events on
//! macOS while a build writes thousands of files, is read again when a file opens: the word just
//! added is no longer reported, and no restart is needed.

use std::{fs, time::Duration};

use crate::tests::{Fixture, zed_client};

/// The message of every finding last published for `path`.
fn published(server: &Fixture, path: &str) -> Vec<String> {
    server
        .published(path)
        .unwrap_or_default()
        .iter()
        .map(|d| d["message"].as_str().unwrap_or("?").to_owned())
        .collect()
}

#[tokio::test]
async fn a_word_added_with_nobody_told_is_a_word_once_a_file_opens() {
    let mut server = Fixture::new(&[
        ("notes.md", "The qzxv sat.\n"),
        ("other.md", "Nothing here.\n"),
    ]);
    server.initialize(zed_client()).await;
    server.initialized().await;
    server.open("notes.md").await;
    assert_eq!(
        published(&server, "notes.md"),
        ["`qzxv` is not a known word"]
    );

    // Written as another window's server writes it, and no `didChangeWatchedFiles` follows.
    fs::create_dir_all(server.user.clone()).unwrap();
    fs::write(server.user.join("words.txt"), "qzxv\n").unwrap();
    let pass = server.next_pass();
    server.open("other.md").await;
    // A server that did not notice would wait for a pass forever.
    tokio::time::timeout(Duration::from_secs(10), server.pass_finished(pass))
        .await
        .expect("opening a file read the changed words file again");
    assert_eq!(published(&server, "notes.md"), Vec::<String>::new());
}
