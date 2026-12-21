//! The editor's settings, or the user's, turn the context tier on: the model is installed when it is not, as a
//! language's pack is, then loaded, and from then on a code action somebody asks for reorders an
//! unknown word's corrections. Off in the settings, or with auto-install off and no model, nothing
//! is installed or loaded, and the second is said.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use expect_test::expect;
use orthra_engine::context::{FakeScorer, Scorer};
use serde_json::{Value, json};

use crate::{
    context::{Models, Phase},
    tests::{Fixture, zed_client},
};

const NOTES: (&str, &str) = ("notes.md", "Fixx the leter, and send it.\n");

/// Models of the test's own: what was asked of them, and a model file that is only a name.
#[derive(Default)]
struct Pretend {
    asked: Mutex<Vec<String>>,
}

impl Models for Pretend {
    fn installed(&self, name: &str, models: &Path) -> Result<Option<PathBuf>, String> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("installed? {name}"));
        let file = models.join(name);
        Ok(file.is_file().then_some(file))
    }

    fn install(&self, name: &str, models: &Path) -> Result<PathBuf, String> {
        self.asked.lock().unwrap().push(format!("install {name}"));
        std::fs::create_dir_all(models).map_err(|err| err.to_string())?;
        std::fs::write(models.join(name), "a model").map_err(|err| err.to_string())?;
        Ok(models.join(name))
    }

    fn load(&self, file: &Path) -> Result<Arc<dyn Scorer>, String> {
        let name = file.file_name().unwrap().to_string_lossy();
        self.asked.lock().unwrap().push(format!("load {name}"));
        Ok(Arc::new(FakeScorer))
    }
}

/// The corrections offered for `leter` when somebody asks for the actions.
async fn offered(server: &mut Fixture) -> String {
    server.open("notes.md").await;
    let range =
        json!({ "start": { "line": 0, "character": 10 }, "end": { "line": 0, "character": 10 } });
    let actions = server
        .actions_in(
            "notes.md",
            range,
            json!({ "diagnostics": [], "triggerKind": 1 }),
        )
        .await;
    actions
        .iter()
        .filter_map(|action| action["title"].as_str())
        .filter(|title| title.starts_with("Change to"))
        .map(|title| title.trim_start_matches("Change to "))
        .collect::<Vec<_>>()
        .join(" ")
}

async fn started(files: &[(&str, &str)], options: Value) -> (Fixture, Arc<Pretend>) {
    started_for(files, None, options).await
}

/// [`started`], for a user whose `~/.config/orthra/config.toml` is `user`.
async fn started_for(
    files: &[(&str, &str)],
    user: Option<&str>,
    options: Value,
) -> (Fixture, Arc<Pretend>) {
    let models = Arc::new(Pretend::default());
    let mut server = Fixture::modeling(files, Arc::clone(&models) as Arc<dyn Models>);
    if let Some(settings) = user {
        std::fs::create_dir_all(&server.user).expect("the user's directory");
        std::fs::write(server.user.join("config.toml"), settings).expect("the user's settings");
    }
    let mut phase = server.flow.server().context_phase();
    server.initialize_with(zed_client(), options).await;
    server.initialized().await;
    phase
        .wait_for(|phase| matches!(phase, Phase::On | Phase::Off))
        .await
        .expect("the context tier is turned on or found off");
    server.flow.settle().await;
    (server, models)
}

fn said(server: &Fixture) -> String {
    ["window/showMessage", "window/logMessage"]
        .iter()
        .flat_map(|method| server.flow.params(method))
        .filter_map(|params| params["message"].as_str().map(str::to_owned))
        .filter(|message| message.contains("model") || message.contains("context"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn turned_on_the_model_is_installed_loaded_and_reorders() {
    let (mut server, models) = started(&[NOTES], json!({ "context": { "rank": true } })).await;
    let order = offered(&mut server).await;
    expect![[r#"
        installed? small, install small, load small
        orthra: the context tier is on, with model small: 0.0 MB
        `meter` `deter` `liter` `letter` `later`"#]]
    .assert_eq(&format!(
        "{}\n{}\n{order}",
        models.asked.lock().unwrap().join(", "),
        said(&server)
    ));
}

#[tokio::test]
async fn off_or_with_auto_install_off_nothing_is_installed_and_the_order_is_lexical() {
    let (mut off, off_models) = started(&[NOTES], json!({ "context": { "rank": false } })).await;
    let (mut manual, manual_models) = started(
        &[NOTES, ("orthra.toml", "auto-install = false\n")],
        json!({ "context": { "rank": { "model": "small" } } }),
    )
    .await;
    let (off_order, manual_order) = (offered(&mut off).await, offered(&mut manual).await);
    let asked = |models: &Pretend| models.asked.lock().unwrap().join(", ");
    expect![[r#"
        off: [] `later` `letter` `liter` `deter` `meter`
        auto-install off: [installed? small] `later` `letter` `liter` `deter` `meter`
        orthra: model small is not installed, and auto-install is off: install it with `orthra model install small`. The context tier stays off."#]].assert_eq(&format!(
        "off: [{}] {}\nauto-install off: [{}] {}\n{}",
        asked(&off_models),
        off_order,
        asked(&manual_models),
        manual_order,
        said(&manual)
    ));
}

#[tokio::test]
async fn the_users_settings_turn_it_on_the_editors_turn_it_off_and_the_projects_cannot() {
    const USER: &str = "[context.rank]\nmodel = \"small\"\n";
    let (mut user, user_models) = started_for(&[NOTES], Some(USER), json!({})).await;
    let (mut editor, editor_models) = started_for(
        &[NOTES],
        Some(USER),
        json!({ "context": { "rank": false } }),
    )
    .await;
    let (mut project, project_models) = started_for(
        &[NOTES, ("orthra.toml", "[context]\nrank = true\n")],
        None,
        json!({}),
    )
    .await;
    let asked = |models: &Pretend| models.asked.lock().unwrap().join(", ");
    let shown = |server: &Fixture| {
        server
            .flow
            .params("window/showMessage")
            .iter()
            .filter_map(|params| params["message"].as_str())
            .map(|message| message.replace(&*server.root.to_string_lossy(), "<root>"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let log = [
        format!(
            "user's on: [{}] {}",
            asked(&user_models),
            offered(&mut user).await
        ),
        format!(
            "editor's off: [{}] {}",
            asked(&editor_models),
            offered(&mut editor).await
        ),
        format!(
            "project's: [{}] {}",
            asked(&project_models),
            offered(&mut project).await
        ),
        shown(&project),
    ];
    expect![[r#"
        user's on: [installed? small, install small, load small] `meter` `deter` `liter` `letter` `later`
        editor's off: [] `later` `letter` `liter` `deter` `meter`
        project's: [] `later` `letter` `liter` `deter` `meter`
        orthra: <root>/orthra.toml: context is the user's setting, in ~/.config/orthra/config.toml or the editor's: whether to spend a machine's memory on a model is not the project's to say"#]].assert_eq(&log.join("\n"));
}

/// The corrections offered for `leter`, asked for, on the paused clock: the open document is
/// already published.
async fn asked(server: &mut Fixture) -> String {
    let range =
        json!({ "start": { "line": 0, "character": 10 }, "end": { "line": 0, "character": 10 } });
    let actions = server
        .actions_in(
            "notes.md",
            range,
            json!({ "diagnostics": [], "triggerKind": 1 }),
        )
        .await;
    actions
        .iter()
        .filter_map(|action| action["title"].as_str())
        .filter(|title| title.starts_with("Change to"))
        .map(|title| title.trim_start_matches("Change to "))
        .collect::<Vec<_>>()
        .join(" ")
}

#[tokio::test(start_paused = true)]
async fn left_unasked_the_model_is_unloaded_and_the_next_asked_action_loads_it_again() {
    let (mut server, models) = started(
        &[NOTES],
        json!({ "context": { "rank": { "idleUnload": 60 } } }),
    )
    .await;
    server.open("notes.md").await;
    let mut phase = server.flow.server().context_phase();
    let mut log = vec![format!("on: {}", asked(&mut server).await)];

    // A minute unasked.
    tokio::time::advance(std::time::Duration::from_secs(61)).await;
    phase
        .wait_for(|phase| *phase == Phase::Unloaded)
        .await
        .expect("unloaded");
    log.push(format!("unloaded, asked: {}", asked(&mut server).await));
    phase
        .wait_for(|phase| *phase == Phase::On)
        .await
        .expect("loaded again");
    log.push(format!("loaded again, asked: {}", asked(&mut server).await));
    server.flow.settle().await;
    log.push(models.asked.lock().unwrap().join(", "));
    log.push(said(&server));
    expect![[r#"
        on: `meter` `deter` `liter` `letter` `later`
        unloaded, asked: `later` `letter` `liter` `deter` `meter`
        loaded again, asked: `meter` `deter` `liter` `letter` `later`
        installed? small, install small, load small, installed? small, load small
        orthra: the context tier is on, with model small: 0.0 MB
        orthra: model small unloaded after 60 s unasked (0.0 MB); the next code action asked loads it again
        orthra: the context tier is on, with model small: 0.0 MB"#]].assert_eq(&log.join("\n"));
}
