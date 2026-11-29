use expect_test::expect;

use super::to_utf8;

/// A dictionary written in `encoding`, read back: its `SET` line and its words, or the error.
fn read(set: Option<&str>, encoding: &'static encoding_rs::Encoding, words: &[&str]) -> String {
    let aff = match set {
        Some(set) => format!("SET {set}\nTRY abc\n"),
        None => "TRY abc\n".to_owned(),
    };
    let dic = format!("{}\n{}\n", words.len(), words.join("\n"));
    let (aff, _, _) = encoding.encode(&aff);
    let (dic, _, _) = encoding.encode(&dic);
    match to_utf8(&aff, &dic) {
        Ok((aff, dic)) => format!(
            "{} | {}",
            aff.lines().next().unwrap_or_default(),
            dic.lines().skip(1).collect::<Vec<_>>().join(" ")
        ),
        Err(err) => format!("error: {}", err.0),
    }
}

/// Each encoding a dictionary can name is read as UTF-8, and says so; with no `SET`, UTF-8 stays
/// UTF-8 and anything else is ISO8859-1, as Hunspell reads it.
#[test]
fn a_dictionary_is_read_in_the_encoding_it_names() {
    let got = [
        read(
            Some("ISO8859-2"),
            encoding_rs::ISO_8859_2,
            &["zażółć", "gęślą"],
        ),
        read(Some("KOI8-U"), encoding_rs::KOI8_U, &["ґанок", "їжак"]),
        read(
            Some("microsoft-cp1251"),
            encoding_rs::WINDOWS_1251,
            &["щастие"],
        ),
        read(Some("UTF-8"), encoding_rs::UTF_8, &["naïve"]),
        read(None, encoding_rs::UTF_8, &["café"]),
        read(None, encoding_rs::WINDOWS_1252, &["café"]),
    ];
    expect![[r#"
        SET UTF-8 | zażółć gęślą
        SET UTF-8 | ґанок їжак
        SET UTF-8 | щастие
        SET UTF-8 | naïve
        TRY abc | café
        TRY abc | café"#]]
    .assert_eq(&got.join("\n"));
}

/// An encoding orthra does not know, and bytes that are not in the encoding named, are errors: a
/// dictionary read wrong would accept nothing, and say nothing.
#[test]
fn an_unknown_encoding_or_a_wrong_byte_is_an_error() {
    let unknown = to_utf8(b"SET ISCII-DEVANAGARI\n", b"0\n").unwrap_err().0;
    let wrong = to_utf8(b"SET UTF-8\n", b"1\ncaf\xe9\n").unwrap_err().0;
    expect![[r#"
        SET ISCII-DEVANAGARI: not an encoding orthra reads
        the .dic is not UTF-8 as its .aff says"#]]
    .assert_eq(&format!("{unknown}\n{wrong}"));
}
