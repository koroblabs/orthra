//! The engine as the harness's subject, so every dimension runs on the real pipeline.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

use orthra_harness::subject::{Edit, Observed, Session, Subject};
use orthra_packs::{Packs, installed};
use orthra_testkit::fixture::Fixture;

use crate::{Engine, Parsed};

/// Packs are read once per test process, as they are once per server.
pub(super) fn packs() -> Arc<Packs> {
    static PACKS: OnceLock<Arc<Packs>> = OnceLock::new();
    PACKS
        .get_or_init(|| Arc::new(Packs::builtin(&["en-US"]).expect("en-US loads")))
        .clone()
}

/// The packs a fixture's subject asks for with `lang=`.
fn packs_for(fixture: &Fixture) -> Arc<Packs> {
    match &fixture.subject().languages {
        Some(tags) => packs_of(&tags.iter().map(String::as_str).collect::<Vec<_>>()),
        None => packs(),
    }
}

/// The packs `tags` names, each set read once per test process. uk-UA is installed, not built in,
/// and a test cannot fetch dict_uk: it is installed from [`UKRAINIAN`] instead.
pub(super) fn packs_of(tags: &[&str]) -> Arc<Packs> {
    static SETS: OnceLock<Mutex<HashMap<Vec<String>, Arc<Packs>>>> = OnceLock::new();
    let mut sets = SETS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    sets.entry(tags.iter().map(|tag| (*tag).to_owned()).collect())
        .or_insert_with(|| {
            let (packs, missing) =
                Packs::load(tags, Some(ukrainian_installed())).expect("the fixture's packs load");
            assert!(missing.is_empty(), "{missing:?} not installed");
            Arc::new(packs)
        })
        .clone()
}

/// The Ukrainian words the fixtures write correctly, standing in for dict_uk, each as dict_uk
/// writes it, with `'`. Every one is on the first line of `corpora/packs/uk-UA.txt`, which `just
/// pack-smoke uk-UA` holds dict_uk itself to, so the stand-in accepts nothing dict_uk refuses.
pub(super) const UKRAINIAN: &[&str] = &[
    "будь",
    "будь-який",
    "викликайте",
    "з",
    "з'ясований",
    "і",
    "кешу",
    "ласка",
    "м'ятний",
    "не",
    "п'ятий",
    "повертає",
    "потоку",
    "привіт",
    "стан",
    "це",
];

/// A directory of the test process's own with uk-UA installed from [`UKRAINIAN`].
fn ukrainian_installed() -> &'static std::path::Path {
    static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("orthra-engine-uk-{}", std::process::id()));
        let uk = installed::Install::of("uk-UA")
            .expect("uk-UA is an installed pack")
            .expect("its install.toml reads");
        let at = uk.dir(&dir);
        std::fs::create_dir_all(&at).expect("the temporary directory is writable");
        let aff = "SET UTF-8\n";
        let dic = format!("{}\n{}\n", UKRAINIAN.len(), UKRAINIAN.join("\n"));
        let write = |name: &str, bytes: &[u8]| {
            std::fs::write(at.join(name), bytes).expect("the temporary directory is writable");
        };
        write("uk_UA.aff", aff.as_bytes());
        write("uk_UA.dic", dic.as_bytes());
        write("uk_50k.txt", "привіт 1\n".as_bytes());
        write(
            "uk_UA.fst",
            &installed::compile(aff, &dic)
                .expect("the stand-in compiles")
                .forms,
        );
        dir
    })
}

#[derive(Debug)]
pub(super) struct Orthra;

/// The same engine, each language that has rules for the lexer read by it, measured or not, and
/// each that has a grammar read by tree-sitter: every fixture holds the two engines to the same
/// findings, through every dimension, edits and random edits included.
#[derive(Debug)]
pub(super) struct ByLexer;

impl Subject for ByLexer {
    type Session = OrthraSession;

    fn open(&self, fixture: &Fixture, text: &str) -> OrthraSession {
        let mut session = Orthra.open(fixture, text);
        session.engine.read_by_lexer();
        session
    }

    fn neutral_line(&self, fixture: &Fixture) -> Option<String> {
        Orthra.neutral_line(fixture)
    }
}

#[derive(Debug)]
pub(super) struct ByTreeSitter;

impl Subject for ByTreeSitter {
    type Session = OrthraSession;

    fn open(&self, fixture: &Fixture, text: &str) -> OrthraSession {
        let mut session = Orthra.open(fixture, text);
        session.engine.read_by_tree_sitter();
        session
    }

    fn neutral_line(&self, fixture: &Fixture) -> Option<String> {
        Orthra.neutral_line(fixture)
    }
}

impl Orthra {
    /// The subject's language: its `host=` flag, or what its path says.
    pub(super) fn language(fixture: &Fixture) -> String {
        let subject = fixture.subject();
        subject.host.clone().unwrap_or_else(|| {
            Engine::with_packs(packs())
                .language_for_path(&subject.path)
                .unwrap_or_else(|| panic!("no host claims {}", subject.path))
                .to_owned()
        })
    }

    /// A finding as a snapshot shows it: the code, then the fixes when there are any.
    pub(super) fn label(finding: &crate::Finding) -> String {
        match finding.fixes.as_slice() {
            [] => finding.code.0.to_owned(),
            fixes => format!("{} -> {}", finding.code.0, fixes.join(", ")),
        }
    }
}

impl Subject for Orthra {
    type Session = OrthraSession;

    fn open(&self, fixture: &Fixture, text: &str) -> OrthraSession {
        OrthraSession {
            engine: Engine::with_packs(packs_for(fixture)),
            language: Orthra::language(fixture),
            text: text.to_owned(),
            parsed: Parsed::default(),
        }
    }

    fn neutral_line(&self, fixture: &Fixture) -> Option<String> {
        // Cyrillic with only English enabled is never checked, so the line is inert wherever it is
        // prose. In code it has to be a comment, or it is a syntax error that can change how the
        // rest of the file parses.
        let language = Orthra::language(fixture);
        let conventions = Engine::with_packs(packs()).conventions(&language)?;
        // A language with no line comment has a block comment, CSS's `/* */`, or no comment at all.
        Some(
            match (conventions.line_comment, conventions.block_comment) {
                (Some(marker), _) => format!("{marker} Привіт 👋\n"),
                (None, Some((open, close))) => format!("{open} Привіт 👋 {close}\n"),
                (None, None) => "Привіт 👋\n".to_owned(),
            },
        )
    }
}

#[derive(Debug)]
pub(super) struct OrthraSession {
    engine: Engine,
    language: String,
    text: String,
    /// Kept between checks and told of every edit, as the server keeps it: `incremental ==
    /// from-scratch` holds a reused parse to the fresh one's findings.
    parsed: Parsed,
}

impl Session for OrthraSession {
    fn text(&self) -> &str {
        &self.text
    }

    fn edit(&mut self, edit: &Edit) {
        self.parsed.edit(&self.text, edit.range, &edit.insert);
        edit.apply(&mut self.text);
    }

    fn findings(&mut self) -> Vec<Observed> {
        let kept = self
            .engine
            .check_reusing(&self.language, &self.text, &mut self.parsed);
        // What a document's last check kept saves work and never changes an answer: the same
        // findings as a check of the text alone, after every edit of every fixture.
        assert_eq!(
            kept,
            self.engine.check(&self.language, &self.text),
            "a check with what was kept disagrees with one of the text alone:\n{}",
            self.text
        );
        kept.iter()
            .map(|finding| Observed::lexical(finding.range, Orthra::label(finding)))
            .collect()
    }

    fn bump_epoch(&mut self) {
        self.engine.bump_epoch();
    }

    fn set_context(&mut self, _: bool) {
        // No context tier yet: on or off, the same lexical findings, which is the invariant.
    }
}
