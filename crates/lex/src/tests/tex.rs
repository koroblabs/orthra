//! TeX's text is prose, cut at commands, comments, math and code: what an author wrote, and not
//! what a key, a path or a formula holds.

use expect_test::expect;

use super::check;

const LATEX: &str = r##"
[tex]
skip = ["label", "ref", "cite", "usepackage", "documentclass", "begin", "end", "includegraphics"]
first = ["href"]
environments = ["verbatim", "equation"]
"##;

#[test]
fn tex_text_is_prose_and_commands_math_and_code_are_not() {
    check(
        LATEX,
        r#"\documentclass[11pt]{article}
\usepackage{amsmath} % for the equations
\section{Recieved results}\label{sec:results}
As \cite{knuth84} shows, $e^{i\pi} = -1$ and \emph{teh} rest, see Section~\ref{sec:results}.
\begin{equation}
  x = \frac{a}{b}
\end{equation}
Schr\"odinger and hy\-phen work \verb|qzx_code| well, 50\% of the time.
\href{https://example.com}{the link text}
\begin{verbatim}
raw qzxv code
\end{verbatim}
"#,
        expect![[r#"
            Prose "\n"
            Prose " "
            Comment " for the equations"
            Prose "\n"
            Prose "Recieved results"
            Prose "\nAs "
            Prose " shows, "
            Prose " and "
            Prose "teh"
            Prose " rest, see Section"
            Prose ".\n"
            Prose "\n"
            Prose " and "
            Prose " work "
            Prose " well, 50"
            Prose " of the time.\n"
            Prose "the link text"
            Prose "\n"
            Prose "\n""#]],
    );
}
