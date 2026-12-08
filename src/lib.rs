//! Mermaid Studio syntax provider for OpenIDEA:
//! native syntax highlighting, structure view (outline), and code folding
//! for `.mmd` and `.mermaid` files via `openidea_plugin::syntax::SyntaxProvider`.

use openidea_plugin::syntax::{
    Fold, FoldKind, Highlight, Symbol, SymbolKind, SyntaxProvider, Token, bracket_folds,
};
use openidea_plugin::{Error, Invocation, Plugin, register_plugin};
use std::ops::Range;

#[derive(Default)]
pub struct MermaidStudio;

impl Plugin for MermaidStudio {
    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(Error::NotFound(format!("command {id}")))
    }
}

impl SyntaxProvider for MermaidStudio {
    fn highlights(&mut self, _language: &str, text: &str) -> Vec<Token> {
        compute_highlights(text)
    }

    fn outline(&mut self, _language: &str, text: &str) -> Vec<Symbol> {
        compute_outline(text)
    }

    fn folding(&mut self, _language: &str, text: &str) -> Vec<Fold> {
        compute_folding(text)
    }
}

register_plugin!(MermaidStudio, syntax);

// ---------------------------------------------------------------------------
// Diagram mode & constants
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DiagramKind {
    Unknown,
    Flowchart,
    Sequence,
    Er,
    Gantt,
    Class,
    State,
    GitGraph,
    Pie,
    Generic,
}

const DIAGRAM_HEADERS: &[(&str, DiagramKind)] = &[
    ("flowchart", DiagramKind::Flowchart),
    ("flowchart-elk", DiagramKind::Flowchart),
    ("flowchart-v2", DiagramKind::Flowchart),
    ("graph", DiagramKind::Flowchart),
    ("sequenceDiagram", DiagramKind::Sequence),
    ("erDiagram", DiagramKind::Er),
    ("gantt", DiagramKind::Gantt),
    ("classDiagram", DiagramKind::Class),
    ("classDiagram-v2", DiagramKind::Class),
    ("stateDiagram", DiagramKind::State),
    ("stateDiagram-v2", DiagramKind::State),
    ("gitGraph", DiagramKind::GitGraph),
    ("pie", DiagramKind::Pie),
    ("mindmap", DiagramKind::Generic),
    ("timeline", DiagramKind::Generic),
    ("journey", DiagramKind::Generic),
    ("quadrantChart", DiagramKind::Generic),
    ("requirementDiagram", DiagramKind::Generic),
    ("sankey-beta", DiagramKind::Generic),
    ("xychart-beta", DiagramKind::Generic),
    ("block-beta", DiagramKind::Generic),
    ("packet-beta", DiagramKind::Generic),
    ("kanban", DiagramKind::Generic),
    ("architecture-beta", DiagramKind::Generic),
    ("zenuml", DiagramKind::Sequence),
    ("C4Context", DiagramKind::Generic),
    ("C4Container", DiagramKind::Generic),
    ("C4Component", DiagramKind::Generic),
    ("C4Dynamic", DiagramKind::Generic),
    ("C4Deployment", DiagramKind::Generic),
];

const DIRECTIONS: &[&str] = &["TB", "TD", "BT", "RL", "LR"];

const GENERAL_KEYWORDS: &[&str] = &[
    "subgraph",
    "end",
    "direction",
    "style",
    "classDef",
    "class",
    "linkStyle",
    "click",
    "call",
    "href",
    "accTitle",
    "accDescr",
    "title",
    "section",
    "note",
    "Note",
    "state",
    "as",
    "namespace",
    "showData",
];

const SEQUENCE_BLOCK_KEYWORDS: &[&str] = &[
    "alt", "else", "opt", "loop", "par", "and", "critical", "option", "break", "box",
];

const SEQUENCE_PARTICIPANT_KEYWORDS: &[&str] = &["participant", "actor", "create", "destroy"];

const SEQUENCE_SINGLE_KEYWORDS: &[&str] = &["autonumber", "activate", "deactivate", "end"];

const GANTT_META_KEYWORDS: &[&str] = &[
    "dateFormat",
    "axisFormat",
    "tickInterval",
    "excludes",
    "includes",
    "todayMarker",
    "weekday",
    "weekend",
];

const GANTT_TASK_KEYWORDS: &[&str] = &[
    "done",
    "active",
    "crit",
    "milestone",
    "after",
    "until",
    "vert",
];

const GIT_KEYWORDS: &[&str] = &[
    "commit",
    "branch",
    "checkout",
    "switch",
    "merge",
    "cherry-pick",
];

const GIT_CONSTANTS: &[&str] = &["NORMAL", "REVERSE", "HIGHLIGHT"];

const ER_CONSTRAINTS: &[&str] = &["PK", "FK", "UK"];

const FOLD_OPEN_KEYWORDS: &[&str] = &[
    "subgraph", "rect", "alt", "opt", "loop", "par", "critical", "break", "box",
];

// ---------------------------------------------------------------------------
// Token builder (strictly sorted, non-overlapping, valid UTF-8 ranges)
// ---------------------------------------------------------------------------

struct TokenBuilder {
    tokens: Vec<Token>,
    last_end: usize,
}

impl TokenBuilder {
    fn new() -> Self {
        Self {
            tokens: Vec::new(),
            last_end: 0,
        }
    }

    fn push(&mut self, start: usize, end: usize, kind: Highlight) {
        if end > start && start >= self.last_end {
            self.tokens.push(Token {
                range: start..end,
                kind,
            });
            self.last_end = end;
        }
    }

    fn finish(self) -> Vec<Token> {
        self.tokens
    }
}

// ---------------------------------------------------------------------------
// Line iteration helper (preserves exact UTF-8 byte offsets)
// ---------------------------------------------------------------------------

struct LineSlice<'a> {
    line_num: u32,
    start: usize,
    text: &'a str, // without trailing \r or \n
}

fn iter_lines(text: &str) -> Vec<LineSlice<'_>> {
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut line_num = 0u32;
    while i <= bytes.len() {
        let line_start = i;
        while i < bytes.len() && bytes[i] != b'\n' {
            i += 1;
        }
        let mut line_end = i;
        if line_end > line_start && bytes[line_end - 1] == b'\r' {
            line_end -= 1;
        }
        lines.push(LineSlice {
            line_num,
            start: line_start,
            text: &text[line_start..line_end],
        });
        line_num += 1;
        if i == bytes.len() {
            break;
        }
        i += 1; // skip '\n'
    }
    lines
}

fn trim_bounds(s: &str) -> Option<(usize, usize)> {
    let start = s.find(|c: char| !c.is_whitespace())?;
    let end = s.rfind(|c: char| !c.is_whitespace()).map(|idx| {
        let ch = s[idx..].chars().next().unwrap();
        idx + ch.len_utf8()
    })?;
    Some((start, end))
}

fn first_word(s: &str) -> Option<(usize, usize, &str)> {
    let start = s.find(|c: char| !c.is_whitespace())?;
    let rest = &s[start..];
    let len = rest
        .find(|c: char| {
            c.is_whitespace() || matches!(c, '[' | ']' | '(' | ')' | '{' | '}' | ':' | ',' | ';')
        })
        .unwrap_or(rest.len());
    if len == 0 {
        return None;
    }
    Some((start, start + len, &s[start..start + len]))
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_word_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn detect_header(word: &str) -> Option<DiagramKind> {
    DIAGRAM_HEADERS
        .iter()
        .find(|(h, _)| *h == word)
        .map(|(_, k)| *k)
}

// ---------------------------------------------------------------------------
// Highlighting
// ---------------------------------------------------------------------------

fn compute_highlights(text: &str) -> Vec<Token> {
    let mut tb = TokenBuilder::new();
    let mut mode = DiagramKind::Unknown;
    let mut brace_depth: usize = 0;

    for line in iter_lines(text) {
        let raw = line.text;
        let base = line.start;
        let Some((trim_s, trim_e)) = trim_bounds(raw) else {
            continue;
        };
        let trimmed = &raw[trim_s..trim_e];

        // 1. Directive `%%{...}%%` or comment `%% ...`
        if trimmed.starts_with("%%") {
            let kind = if trimmed.starts_with("%%{") {
                Highlight::Macro
            } else {
                Highlight::Comment
            };
            tb.push(base + trim_s, base + trim_e, kind);
            continue;
        }

        // Strip trailing inline `%%` comment (outside quotes)
        let comment_pos = find_inline_comment(raw);
        let code_end = comment_pos.unwrap_or(raw.len());
        let code = &raw[..code_end];

        // 2. Check diagram header on first meaningful line
        if let Some((ws, we, w)) = first_word(code)
            && let Some(detected) = detect_header(w)
        {
            mode = detected;
            tb.push(base + ws, base + we, Highlight::Keyword);
            // Highlight optional direction / title / showData after header
            let after = &code[we..];
            if !after.trim().is_empty() {
                lex_generic_segment(&mut tb, base + we, after, mode);
            }
            if let Some(cpos) = comment_pos {
                tb.push(base + cpos, base + trim_e.max(cpos), Highlight::Comment);
            }
            continue;
        }

        // 3. Diagram-specific line highlighting
        match mode {
            DiagramKind::Sequence => highlight_sequence_line(&mut tb, base, code),
            DiagramKind::Er => {
                highlight_er_line(&mut tb, base, code, brace_depth);
                if find_er_connector(code).is_none() {
                    brace_depth = update_brace_depth(code, brace_depth);
                }
            }
            DiagramKind::Gantt => highlight_gantt_line(&mut tb, base, code),
            DiagramKind::Flowchart => highlight_flowchart_line(&mut tb, base, code),
            DiagramKind::Class => {
                highlight_class_line(&mut tb, base, code, brace_depth);
                brace_depth = update_brace_depth(code, brace_depth);
            }
            DiagramKind::State => {
                highlight_state_line(&mut tb, base, code);
                brace_depth = update_brace_depth(code, brace_depth);
            }
            DiagramKind::GitGraph => highlight_git_line(&mut tb, base, code),
            DiagramKind::Pie => highlight_pie_line(&mut tb, base, code),
            DiagramKind::Unknown | DiagramKind::Generic => {
                lex_generic_segment(&mut tb, base, code, mode);
                brace_depth = update_brace_depth(code, brace_depth);
            }
        }

        if let Some(cpos) = comment_pos {
            let cend = trim_bounds(&raw[cpos..])
                .map(|(_, e)| cpos + e)
                .unwrap_or(raw.len());
            tb.push(base + cpos, base + cend, Highlight::Comment);
        }
    }

    tb.finish()
}

fn find_inline_comment(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_quote = !in_quote;
        } else if !in_quote && bytes[i] == b'%' && bytes[i + 1] == b'%' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn update_brace_depth(code: &str, mut depth: usize) -> usize {
    let bytes = code.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_quote = !in_quote;
        } else if !in_quote {
            if b == b'{' {
                depth += 1;
            } else if b == b'}' {
                depth = depth.saturating_sub(1);
            }
        }
        i += 1;
    }
    depth
}

// --- Sequence diagram highlighting -----------------------------------------

fn highlight_sequence_line(tb: &mut TokenBuilder, base: usize, code: &str) {
    let Some((ws, we, word)) = first_word(code) else {
        return;
    };

    // `participant IDE as OpenIDEA Client` / `actor User as Developer`
    if SEQUENCE_PARTICIPANT_KEYWORDS.contains(&word) {
        tb.push(base + ws, base + we, Highlight::Keyword);
        let rest = &code[we..];
        let mut cursor = we;
        // Handle `create participant X as Y`
        if (word == "create" || word == "destroy")
            && let Some((ns, ne, nw)) = first_word(rest)
            && matches!(nw, "participant" | "actor")
        {
            tb.push(base + cursor + ns, base + cursor + ne, Highlight::Keyword);
            cursor += ne;
        }
        let after = &code[cursor..];
        if let Some((is, ie, _)) = first_word(after) {
            tb.push(base + cursor + is, base + cursor + ie, Highlight::Type);
            cursor += ie;
        }
        let tail = &code[cursor..];
        if let Some((as_s, as_e, as_w)) = first_word(tail)
            && as_w == "as"
        {
            tb.push(base + cursor + as_s, base + cursor + as_e, Highlight::Keyword);
            let label_base = cursor + as_e;
            if let Some((ls, le)) = trim_bounds(&code[label_base..]) {
                tb.push(base + label_base + ls, base + label_base + le, Highlight::String);
            }
        }
        return;
    }

    // `rect rgb(99, 102, 241, 0.12)`
    if word == "rect" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        lex_color_or_expr(tb, base + we, &code[we..]);
        return;
    }

    // `Note over IDE,API: Message` / `Note left of User: Message` / `Note right of User: Message`
    if word.eq_ignore_ascii_case("note") {
        tb.push(base + ws, base + we, Highlight::Keyword);
        let rest = &code[we..];
        let colon = rest.find(':');
        let head = match colon {
            Some(c) => &rest[..c],
            None => rest,
        };
        let mut pos = 0usize;
        while pos < head.len() {
            let b = head.as_bytes()[pos];
            if b.is_ascii_whitespace() {
                pos += 1;
            } else if b == b',' {
                tb.push(base + we + pos, base + we + pos + 1, Highlight::Punctuation);
                pos += 1;
            } else if is_word_start(b) {
                let s = pos;
                while pos < head.len() && is_ident_byte(head.as_bytes()[pos]) {
                    pos += 1;
                }
                let tok = &head[s..pos];
                let kind = if matches!(tok, "over" | "left" | "right" | "of") {
                    Highlight::Keyword
                } else {
                    Highlight::Type
                };
                tb.push(base + we + s, base + we + pos, kind);
            } else {
                pos += head[pos..].chars().next().map_or(1, char::len_utf8);
            }
        }
        if let Some(c) = colon {
            tb.push(base + we + c, base + we + c + 1, Highlight::Punctuation);
            if let Some((ms, me)) = trim_bounds(&rest[c + 1..]) {
                tb.push(base + we + c + 1 + ms, base + we + c + 1 + me, Highlight::String);
            }
        }
        return;
    }

    // `alt Token Valid`, `else Token Expired`, `loop ...`, `opt ...`, `par ...`, `and ...`
    if SEQUENCE_BLOCK_KEYWORDS.contains(&word) {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((ls, le)) = trim_bounds(&code[we..]) {
            tb.push(base + we + ls, base + we + le, Highlight::StringSpecial);
        }
        return;
    }

    // `autonumber`, `end`, `activate X`, `deactivate X`
    if SEQUENCE_SINGLE_KEYWORDS.contains(&word) {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((is, ie, _)) = first_word(&code[we..]) {
            tb.push(base + we + is, base + we + ie, Highlight::Type);
        }
        return;
    }

    // `title ...`
    if word == "title" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((ts, te)) = trim_bounds(&code[we..]) {
            tb.push(base + we + ts, base + we + te, Highlight::String);
        }
        return;
    }

    // Message line: `User->>IDE: Click "Sign In"` / `Auth-->>IDE: 200 OK`
    if let Some((arrow_s, arrow_e)) = find_sequence_arrow(code) {
        if let Some((ls, le)) = trim_bounds(&code[..arrow_s]) {
            tb.push(base + ls, base + le, Highlight::Type);
        }
        tb.push(base + arrow_s, base + arrow_e, Highlight::Operator);
        let after = &code[arrow_e..];
        if let Some(colon) = after.find(':') {
            if let Some((rs, re)) = trim_bounds(&after[..colon]) {
                tb.push(base + arrow_e + rs, base + arrow_e + re, Highlight::Type);
            }
            tb.push(
                base + arrow_e + colon,
                base + arrow_e + colon + 1,
                Highlight::Punctuation,
            );
            if let Some((ms, me)) = trim_bounds(&after[colon + 1..]) {
                tb.push(
                    base + arrow_e + colon + 1 + ms,
                    base + arrow_e + colon + 1 + me,
                    Highlight::String,
                );
            }
        } else if let Some((rs, re)) = trim_bounds(after) {
            tb.push(base + arrow_e + rs, base + arrow_e + re, Highlight::Type);
        }
        return;
    }

    lex_generic_segment(tb, base, code, DiagramKind::Sequence);
}

fn find_sequence_arrow(line: &str) -> Option<(usize, usize)> {
    // Ordered longest-first so `-->>` matches before `-->` or `->>`
    const ARROWS: &[&str] = &[
        "<<-->>", "<<->>", "-->>", "->>", "-->", "->", "--x", "-x", "--)", "-)",
    ];
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' {
            break; // arrows only appear before the message colon
        }
        for arrow in ARROWS {
            if line[i..].starts_with(arrow) {
                let mut end = i + arrow.len();
                // Optional activation suffix `+` or `-` (e.g. `A->>+B:`)
                if matches!(bytes.get(end), Some(b'+' | b'-')) {
                    end += 1;
                }
                return Some((i, end));
            }
        }
        i += line[i..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

// --- Flowchart highlighting ------------------------------------------------

fn highlight_flowchart_line(tb: &mut TokenBuilder, base: usize, code: &str) {
    let Some((ws, we, word)) = first_word(code) else {
        return;
    };

    // `subgraph Clients["Client Layer"]` or `subgraph Client Layer`
    if word == "subgraph" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        let rest = &code[we..];
        if let Some(bracket) = rest.find('[') {
            if let Some((is, ie)) = trim_bounds(&rest[..bracket]) {
                tb.push(base + we + is, base + we + ie, Highlight::Function);
            }
            lex_flowchart_expr(tb, base + we + bracket, &rest[bracket..]);
        } else if let Some((ts, te)) = trim_bounds(rest) {
            tb.push(base + we + ts, base + we + te, Highlight::Function);
        }
        return;
    }

    if word == "end" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        return;
    }

    if word == "direction" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((ds, de, dw)) = first_word(&code[we..]) {
            let kind = if DIRECTIONS.contains(&dw) {
                Highlight::Constant
            } else {
                Highlight::Variable
            };
            tb.push(base + we + ds, base + we + de, kind);
        }
        return;
    }

    // `style GW fill:#6366f1,color:#fff,stroke:#4f46e5`
    // `classDef highlight fill:#f9f,stroke:#333,stroke-width:2px`
    // `linkStyle 0 stroke:#ff3,stroke-width:4px`
    if matches!(word, "style" | "classDef" | "linkStyle") {
        tb.push(base + ws, base + we, Highlight::Keyword);
        let rest = &code[we..];
        if let Some((ts, te, tw)) = first_word(rest) {
            let tkind = if word == "linkStyle"
                && (tw == "default" || tw.bytes().all(|b| b.is_ascii_digit() || b == b','))
            {
                Highlight::Number
            } else {
                Highlight::Type
            };
            tb.push(base + we + ts, base + we + te, tkind);
            lex_css_props(tb, base + we + te, &rest[te..]);
        }
        return;
    }

    // `class A,B highlight`
    if word == "class" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        lex_generic_segment(tb, base + we, &code[we..], DiagramKind::Flowchart);
        return;
    }

    // `click Node "https://..." "Tooltip"`
    if word == "click" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        lex_generic_segment(tb, base + we, &code[we..], DiagramKind::Flowchart);
        return;
    }

    lex_flowchart_expr(tb, base, code);
}

fn lex_flowchart_expr(tb: &mut TokenBuilder, base: usize, s: &str) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Quoted string
        if b == b'"' {
            let end = scan_quoted_string(bytes, i);
            tb.push(base + i, base + end, Highlight::String);
            i = end;
            continue;
        }
        // Edge label `|...|`
        if b == b'|' {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            if let Some(close_rel) = s[i..].find('|') {
                let inner_end = i + close_rel;
                if inner_end > i {
                    let inner = &s[i..inner_end];
                    if inner.starts_with('"') && inner.ends_with('"') && inner.len() >= 2 {
                        tb.push(base + i, base + inner_end, Highlight::String);
                    } else {
                        tb.push(base + i, base + inner_end, Highlight::StringSpecial);
                    }
                }
                tb.push(base + inner_end, base + inner_end + 1, Highlight::Punctuation);
                i = inner_end + 1;
            }
            continue;
        }
        // Node shape open/close delimiters & labels:
        // `(["..."])`, `[("...")]`, `[["..."]]`, `{{"..."}}`, `["..."]`, `("...")`, `{"..."}`
        if let Some((open_len, close_seq)) = match_node_shape_open(&s[i..]) {
            tb.push(base + i, base + i + open_len, Highlight::Punctuation);
            let content_start = i + open_len;
            if let Some(close_rel) = find_shape_close(&s[content_start..], close_seq) {
                let content_end = content_start + close_rel;
                if content_end > content_start {
                    tb.push(base + content_start, base + content_end, Highlight::String);
                }
                tb.push(
                    base + content_end,
                    base + content_end + close_seq.len(),
                    Highlight::Punctuation,
                );
                i = content_end + close_seq.len();
            } else {
                i = content_start;
            }
            continue;
        }
        // Class attachment `:::className`
        if s[i..].starts_with(":::") {
            tb.push(base + i, base + i + 3, Highlight::Operator);
            i += 3;
            let s_id = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                i += 1;
            }
            tb.push(base + s_id, base + i, Highlight::Attribute);
            continue;
        }
        // Flowchart arrows & connectors
        if let Some(arrow_len) = match_flowchart_arrow(&s[i..]) {
            tb.push(base + i, base + i + arrow_len, Highlight::Operator);
            i += arrow_len;
            continue;
        }
        if b == b'&' {
            tb.push(base + i, base + i + 1, Highlight::Operator);
            i += 1;
            continue;
        }
        if matches!(b, b';' | b',' | b':') {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            continue;
        }
        // Identifiers (node IDs)
        if is_word_start(b) {
            let start = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                // Stop before arrow characters like `A-->B` or `A-.->B`
                if bytes[i] == b'-' && match_flowchart_arrow(&s[i..]).is_some() {
                    break;
                }
                i += 1;
            }
            let word = &s[start..i];
            let kind = if GENERAL_KEYWORDS.contains(&word) {
                Highlight::Keyword
            } else if DIRECTIONS.contains(&word) {
                Highlight::Constant
            } else {
                Highlight::Type
            };
            tb.push(base + start, base + i, kind);
            continue;
        }
        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            tb.push(base + start, base + i, Highlight::Number);
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn match_node_shape_open(s: &str) -> Option<(usize, &'static str)> {
    const SHAPES: &[(&str, &str)] = &[
        ("([", "])"),
        ("[(", ")]"),
        ("[[", "]]"),
        ("(((", ")))"),
        ("((", "))"),
        ("{{", "}}"),
        ("[/", "/]"),
        ("[\\", "\\]"),
        ("[", "]"),
        ("(", ")"),
        ("{", "}"),
    ];
    for (open, close) in SHAPES {
        if s.starts_with(open) {
            return Some((open.len(), close));
        }
    }
    None
}

fn find_shape_close(s: &str, close: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if !in_quote && s[i..].starts_with(close) {
            return Some(i);
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn match_flowchart_arrow(s: &str) -> Option<usize> {
    const ARROWS: &[&str] = &[
        "<-->", "<==>", "-.->", "<-.->", "o--o", "x--x", "~~~", "===>", "==>", "===", "--->",
        "-->", "---", "-.-", "--o", "--x", "o--", "x--",
    ];
    for arrow in ARROWS {
        if s.starts_with(arrow) {
            return Some(arrow.len());
        }
    }
    None
}

fn lex_css_props(tb: &mut TokenBuilder, base: usize, s: &str) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b',' || b == b';' {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            continue;
        }
        // Property name up to `:`
        if is_word_start(b) {
            let ps = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                i += 1;
            }
            if bytes.get(i) == Some(&b':') {
                tb.push(base + ps, base + i, Highlight::Property);
                tb.push(base + i, base + i + 1, Highlight::Punctuation);
                i += 1;
                // Value up to `,` or `;`
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                let vs = i;
                while i < bytes.len() && !matches!(bytes[i], b',' | b';') {
                    i += 1;
                }
                if let Some((ts, te)) = trim_bounds(&s[vs..i]) {
                    let val = &s[vs + ts..vs + te];
                    let vkind = if val.starts_with('#') {
                        Highlight::Constant
                    } else if val.as_bytes()[0].is_ascii_digit() {
                        Highlight::Number
                    } else {
                        Highlight::StringSpecial
                    };
                    tb.push(base + vs + ts, base + vs + te, vkind);
                }
                continue;
            } else {
                tb.push(base + ps, base + i, Highlight::Variable);
                continue;
            }
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
}

// --- ER Diagram highlighting -----------------------------------------------

fn highlight_er_line(tb: &mut TokenBuilder, base: usize, code: &str, brace_depth: usize) {
    let Some((ts, te)) = trim_bounds(code) else {
        return;
    };
    let trimmed = &code[ts..te];

    if trimmed == "}" {
        tb.push(base + ts, base + te, Highlight::Punctuation);
        return;
    }

    // Inside `ENTITY { ... }` attribute block: `uuid id PK "comment"`
    if brace_depth > 0 {
        let mut i = ts;
        let bytes = code.as_bytes();
        let mut field_idx = 0usize;
        while i < te {
            let b = bytes[i];
            if b.is_ascii_whitespace() {
                i += 1;
                continue;
            }
            if b == b'"' {
                let end = scan_quoted_string(bytes, i);
                tb.push(base + i, base + end, Highlight::String);
                i = end;
                continue;
            }
            if b == b',' {
                tb.push(base + i, base + i + 1, Highlight::Punctuation);
                i += 1;
                continue;
            }
            if b == b'}' {
                tb.push(base + i, base + i + 1, Highlight::Punctuation);
                i += 1;
                continue;
            }
            let start = i;
            while i < te && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b',' | b'"' | b'}')
            {
                i += 1;
            }
            let tok = &code[start..i];
            let kind = if field_idx == 0 {
                Highlight::Builtin
            } else if field_idx == 1 {
                Highlight::Property
            } else if ER_CONSTRAINTS.contains(&tok) {
                Highlight::Attribute
            } else {
                Highlight::Variable
            };
            tb.push(base + start, base + i, kind);
            field_idx += 1;
        }
        return;
    }

    // Entity block header: `USERS {`
    if trimmed.ends_with('{') {
        let open_pos = code.rfind('{').unwrap();
        if let Some((ns, ne)) = trim_bounds(&code[..open_pos]) {
            tb.push(base + ns, base + ne, Highlight::Type);
        }
        tb.push(base + open_pos, base + open_pos + 1, Highlight::Punctuation);
        return;
    }

    // ER relationship: `USERS ||--o{ ORDERS : places`
    if let Some((op_s, op_e)) = find_er_connector(code) {
        if let Some((ls, le)) = trim_bounds(&code[..op_s]) {
            tb.push(base + ls, base + le, Highlight::Type);
        }
        tb.push(base + op_s, base + op_e, Highlight::Operator);
        let after = &code[op_e..];
        if let Some(colon) = after.find(':') {
            if let Some((rs, re)) = trim_bounds(&after[..colon]) {
                tb.push(base + op_e + rs, base + op_e + re, Highlight::Type);
            }
            tb.push(
                base + op_e + colon,
                base + op_e + colon + 1,
                Highlight::Punctuation,
            );
            if let Some((ms, me)) = trim_bounds(&after[colon + 1..]) {
                tb.push(
                    base + op_e + colon + 1 + ms,
                    base + op_e + colon + 1 + me,
                    Highlight::String,
                );
            }
        } else if let Some((rs, re)) = trim_bounds(after) {
            tb.push(base + op_e + rs, base + op_e + re, Highlight::Type);
        }
        return;
    }

    lex_generic_segment(tb, base, code, DiagramKind::Er);
}

fn find_er_connector(line: &str) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if (bytes[i] == b'-' && bytes[i + 1] == b'-')
            || (bytes[i] == b'.' && bytes[i + 1] == b'.')
        {
            let mut s = i;
            while s > 0 && matches!(bytes[s - 1], b'|' | b'o' | b'}' | b'{') {
                s -= 1;
            }
            let mut e = i + 2;
            while e < bytes.len() && matches!(bytes[e], b'|' | b'o' | b'}' | b'{') {
                e += 1;
            }
            if s < i || e > i + 2 {
                return Some((s, e));
            }
        }
        i += 1;
    }
    None
}

// --- Gantt highlighting ----------------------------------------------------

fn highlight_gantt_line(tb: &mut TokenBuilder, base: usize, code: &str) {
    let Some((ws, we, word)) = first_word(code) else {
        return;
    };

    if word == "title" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((ts, te)) = trim_bounds(&code[we..]) {
            tb.push(base + we + ts, base + we + te, Highlight::String);
        }
        return;
    }

    if word == "section" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((ts, te)) = trim_bounds(&code[we..]) {
            tb.push(base + we + ts, base + we + te, Highlight::Function);
        }
        return;
    }

    if GANTT_META_KEYWORDS.contains(&word) {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((vs, ve)) = trim_bounds(&code[we..]) {
            tb.push(base + we + vs, base + we + ve, Highlight::Constant);
        }
        return;
    }

    // Task line: `Plugin API Research :done, p1, 2026-04-01, 3d`
    if let Some(colon) = code.find(':') {
        if let Some((ls, le)) = trim_bounds(&code[..colon]) {
            tb.push(base + ls, base + le, Highlight::Label);
        }
        tb.push(base + colon, base + colon + 1, Highlight::Punctuation);
        let meta = &code[colon + 1..];
        let mut i = 0usize;
        let bytes = meta.as_bytes();
        while i < bytes.len() {
            let b = bytes[i];
            if b.is_ascii_whitespace() {
                i += 1;
                continue;
            }
            if b == b',' {
                tb.push(base + colon + 1 + i, base + colon + 1 + i + 1, Highlight::Punctuation);
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b',' {
                i += 1;
            }
            let tok = &meta[start..i];
            let kind = if GANTT_TASK_KEYWORDS.contains(&tok) {
                Highlight::Keyword
            } else if tok.as_bytes()[0].is_ascii_digit() {
                Highlight::Number
            } else {
                Highlight::Variable
            };
            tb.push(base + colon + 1 + start, base + colon + 1 + i, kind);
        }
        return;
    }

    lex_generic_segment(tb, base, code, DiagramKind::Gantt);
}

// --- Class / State / GitGraph / Pie highlighting ---------------------------

fn highlight_class_line(tb: &mut TokenBuilder, base: usize, code: &str, brace_depth: usize) {
    let Some((ws, we, word)) = first_word(code) else {
        return;
    };
    if word == "class" || word == "namespace" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        lex_generic_segment(tb, base + we, &code[we..], DiagramKind::Class);
        return;
    }
    if brace_depth > 0 {
        let bytes = code.as_bytes();
        let mut i = ws;
        if matches!(bytes.get(i), Some(b'+' | b'-' | b'#' | b'~')) {
            tb.push(base + i, base + i + 1, Highlight::Operator);
            i += 1;
        }
        lex_generic_segment(tb, base + i, &code[i..], DiagramKind::Class);
        return;
    }
    lex_generic_segment(tb, base, code, DiagramKind::Class);
}

fn highlight_state_line(tb: &mut TokenBuilder, base: usize, code: &str) {
    // Handle `[*]` pseudo-state + transitions `Idle --> Active : trigger`
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if code[i..].starts_with("[*]") {
            tb.push(base + i, base + i + 3, Highlight::Constant);
            i += 3;
            continue;
        }
        if bytes[i] == b':' {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            if let Some((ms, me)) = trim_bounds(&code[i + 1..]) {
                tb.push(base + i + 1 + ms, base + i + 1 + me, Highlight::String);
            }
            return;
        }
        if let Some(alen) = match_flowchart_arrow(&code[i..]) {
            tb.push(base + i, base + i + alen, Highlight::Operator);
            i += alen;
            continue;
        }
        if bytes[i] == b'"' {
            let end = scan_quoted_string(bytes, i);
            tb.push(base + i, base + end, Highlight::String);
            i = end;
            continue;
        }
        if is_word_start(bytes[i]) {
            let s = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                if bytes[i] == b'-' && match_flowchart_arrow(&code[i..]).is_some() {
                    break;
                }
                i += 1;
            }
            let w = &code[s..i];
            let kind = if GENERAL_KEYWORDS.contains(&w) || matches!(w, "fork" | "join" | "choice") {
                Highlight::Keyword
            } else {
                Highlight::Type
            };
            tb.push(base + s, base + i, kind);
            continue;
        }
        if matches!(bytes[i], b'{' | b'}' | b'[' | b']') {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            continue;
        }
        i += code[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn highlight_git_line(tb: &mut TokenBuilder, base: usize, code: &str) {
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'"' {
            let end = scan_quoted_string(bytes, i);
            tb.push(base + i, base + end, Highlight::String);
            i = end;
            continue;
        }
        if b == b':' {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            continue;
        }
        if is_word_start(b) {
            let s = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                i += 1;
            }
            let w = &code[s..i];
            let kind = if GIT_KEYWORDS.contains(&w) {
                Highlight::Keyword
            } else if GIT_CONSTANTS.contains(&w) {
                Highlight::Constant
            } else if bytes.get(i) == Some(&b':') || matches!(w, "id" | "tag" | "type" | "order") {
                Highlight::Property
            } else {
                Highlight::Type
            };
            tb.push(base + s, base + i, kind);
            continue;
        }
        if b.is_ascii_digit() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            tb.push(base + s, base + i, Highlight::Number);
            continue;
        }
        i += code[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn highlight_pie_line(tb: &mut TokenBuilder, base: usize, code: &str) {
    let Some((ws, we, word)) = first_word(code) else {
        return;
    };
    if word == "title" {
        tb.push(base + ws, base + we, Highlight::Keyword);
        if let Some((ts, te)) = trim_bounds(&code[we..]) {
            tb.push(base + we + ts, base + we + te, Highlight::String);
        }
        return;
    }
    lex_generic_segment(tb, base, code, DiagramKind::Pie);
}

// --- Shared expression lexers ----------------------------------------------

fn lex_color_or_expr(tb: &mut TokenBuilder, base: usize, s: &str) {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            tb.push(base + start, base + i, Highlight::Constant);
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            tb.push(base + start, base + i, Highlight::Number);
            continue;
        }
        if is_word_start(b) {
            let start = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                i += 1;
            }
            let kind = if bytes.get(i) == Some(&b'(') {
                Highlight::FunctionCall
            } else {
                Highlight::Constant
            };
            tb.push(base + start, base + i, kind);
            continue;
        }
        if matches!(b, b'(' | b')' | b',') {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn lex_generic_segment(tb: &mut TokenBuilder, base: usize, s: &str, mode: DiagramKind) {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'"' {
            let end = scan_quoted_string(bytes, i);
            tb.push(base + i, base + end, Highlight::String);
            i = end;
            continue;
        }
        if b == b'#' && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit) {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            tb.push(base + start, base + i, Highlight::Constant);
            continue;
        }
        if let Some(alen) = match_class_or_generic_arrow(&s[i..]) {
            tb.push(base + i, base + i + alen, Highlight::Operator);
            i += alen;
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            tb.push(base + start, base + i, Highlight::Number);
            continue;
        }
        if is_word_start(b) {
            let start = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                if bytes[i] == b'-' && match_class_or_generic_arrow(&s[i..]).is_some() {
                    break;
                }
                i += 1;
            }
            let word = &s[start..i];
            let kind = if GENERAL_KEYWORDS.contains(&word) {
                Highlight::Keyword
            } else if DIRECTIONS.contains(&word) && mode == DiagramKind::Flowchart {
                Highlight::Constant
            } else if bytes.get(i) == Some(&b'(') {
                Highlight::Function
            } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                Highlight::Type
            } else {
                Highlight::Variable
            };
            tb.push(base + start, base + i, kind);
            continue;
        }
        if matches!(b, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b':' | b',' | b';') {
            tb.push(base + i, base + i + 1, Highlight::Punctuation);
            i += 1;
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn match_class_or_generic_arrow(s: &str) -> Option<usize> {
    const ARROWS: &[&str] = &[
        "<|--", "--|>", "<|..", "..|>", "*--", "--*", "o--", "--o", "..>", "<..", "-->", "<--",
        "---", "...", "-.->", "==>",
    ];
    for a in ARROWS {
        if s.starts_with(a) {
            return Some(a.len());
        }
    }
    None
}

fn scan_quoted_string(bytes: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

// ---------------------------------------------------------------------------
// Structure View (Outline)
// ---------------------------------------------------------------------------

fn compute_outline(text: &str) -> Vec<Symbol> {
    let mut symbols: Vec<Symbol> = Vec::new();
    let mut mode = DiagramKind::Unknown;
    let mut active_block_parent: Option<usize> = None;
    let mut brace_depth = 0usize;

    for line in iter_lines(text) {
        let base = line.start;
        let raw = line.text;
        let code = &raw[..find_inline_comment(raw).unwrap_or(raw.len())];
        let Some((ws, we, word)) = first_word(code) else {
            continue;
        };

        // Diagram root
        if detect_header(word).is_some() {
            mode = detect_header(word).unwrap();
            let detail = trim_bounds(&code[we..]).map(|(s, e)| code[we + s..we + e].to_string());
            symbols.push(Symbol {
                name: word.to_string(),
                detail,
                kind: SymbolKind::Module,
                range: base + ws..base + code.len(),
                name_range: base + ws..base + we,
                parent: None,
            });
            continue;
        }

        // Flowchart `subgraph ID["Label"]`
        if word == "subgraph" {
            let rest = &code[we..];
            let (name, n_start, n_end, detail) = if let Some(br) = rest.find('[') {
                let id_bounds = trim_bounds(&rest[..br]).unwrap_or((0, br));
                let id = &rest[id_bounds.0..id_bounds.1];
                let lbl = rest[br + 1..]
                    .trim_end_matches(']')
                    .trim()
                    .trim_matches('"')
                    .to_string();
                (
                    id.to_string(),
                    base + we + id_bounds.0,
                    base + we + id_bounds.1,
                    (!lbl.is_empty()).then_some(lbl),
                )
            } else if let Some((ts, te)) = trim_bounds(rest) {
                (
                    rest[ts..te].trim_matches('"').to_string(),
                    base + we + ts,
                    base + we + te,
                    None,
                )
            } else {
                continue;
            };
            symbols.push(Symbol {
                name,
                detail,
                kind: SymbolKind::Namespace,
                range: base + ws..base + code.len(),
                name_range: n_start..n_end,
                parent: None,
            });
            continue;
        }

        // Sequence `participant` / `actor`
        if mode == DiagramKind::Sequence && matches!(word, "participant" | "actor") {
            let rest = &code[we..];
            if let Some((is, ie, id)) = first_word(rest) {
                let detail = rest[ie..].trim().strip_prefix("as").map(|s| s.trim().to_string());
                symbols.push(Symbol {
                    name: id.to_string(),
                    detail,
                    kind: SymbolKind::Variable,
                    range: base + ws..base + code.len(),
                    name_range: base + we + is..base + we + ie,
                    parent: None,
                });
            }
            continue;
        }

        // Gantt `section ...`
        if word == "section"
            && let Some((ts, te)) = trim_bounds(&code[we..])
        {
            symbols.push(Symbol {
                name: code[we + ts..we + te].to_string(),
                detail: None,
                kind: SymbolKind::Namespace,
                range: base + ws..base + code.len(),
                name_range: base + we + ts..base + we + te,
                parent: None,
            });
            continue;
        }

        // `classDef Name ...`
        if word == "classDef"
            && let Some((is, ie, id)) = first_word(&code[we..])
        {
            symbols.push(Symbol {
                name: id.to_string(),
                detail: Some("classDef".to_string()),
                kind: SymbolKind::Constant,
                range: base + ws..base + code.len(),
                name_range: base + we + is..base + we + ie,
                parent: None,
            });
            continue;
        }

        // ER `ENTITY {` + fields
        if mode == DiagramKind::Er {
            let trimmed = code.trim();
            if brace_depth == 0 && trimmed.ends_with('{') {
                let open_pos = code.rfind('{').unwrap();
                if let Some((ns, ne)) = trim_bounds(&code[..open_pos]) {
                    let idx = symbols.len();
                    symbols.push(Symbol {
                        name: code[ns..ne].to_string(),
                        detail: Some("entity".to_string()),
                        kind: SymbolKind::Struct,
                        range: base + ns..base + code.len(),
                        name_range: base + ns..base + ne,
                        parent: None,
                    });
                    active_block_parent = Some(idx);
                }
            } else if brace_depth > 0 && trimmed != "}" {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 2 {
                    let field_type = parts[0];
                    let field_name = parts[1];
                    let name_rel = code.find(field_name).unwrap_or(ws);
                    symbols.push(Symbol {
                        name: field_name.to_string(),
                        detail: Some(field_type.to_string()),
                        kind: SymbolKind::Field,
                        range: base + ws..base + code.len(),
                        name_range: base + name_rel..base + name_rel + field_name.len(),
                        parent: active_block_parent,
                    });
                }
            }
            if find_er_connector(code).is_none() {
                brace_depth = update_brace_depth(code, brace_depth);
                if brace_depth == 0 {
                    active_block_parent = None;
                }
            }
            continue;
        }

        // Class diagram `class Name`
        if mode == DiagramKind::Class
            && word == "class"
            && let Some((is, ie, id)) = first_word(&code[we..])
        {
            symbols.push(Symbol {
                name: id.to_string(),
                detail: None,
                kind: SymbolKind::Class,
                range: base + ws..base + code.len(),
                name_range: base + we + is..base + we + ie,
                parent: None,
            });
            continue;
        }

        // State diagram `state Name`
        if mode == DiagramKind::State
            && word == "state"
            && let Some((is, ie, id)) = first_word(&code[we..])
        {
            symbols.push(Symbol {
                name: id.trim_matches('"').to_string(),
                detail: None,
                kind: SymbolKind::Enum,
                range: base + ws..base + code.len(),
                name_range: base + we + is..base + we + ie,
                parent: None,
            });
        }
    }

    symbols
}

// ---------------------------------------------------------------------------
// Code Folding
// ---------------------------------------------------------------------------

fn compute_folding(text: &str) -> Vec<Fold> {
    let mut folds = Vec::new();
    let mut skip_ranges: Vec<Range<usize>> = Vec::new();
    let mut block_stack: Vec<u32> = Vec::new();
    let mut comment_run_start: Option<u32> = None;
    let mut comment_run_end: u32 = 0;

    for line in iter_lines(text) {
        let base = line.start;
        let raw = line.text;
        let trimmed = raw.trim();

        // Consecutive `%%` comment lines fold
        if trimmed.starts_with("%%") {
            skip_ranges.push(base..base + raw.len());
            if comment_run_start.is_none() {
                comment_run_start = Some(line.line_num);
            }
            comment_run_end = line.line_num;
            continue;
        } else if let Some(cs) = comment_run_start.take()
            && comment_run_end > cs
        {
            folds.push(Fold {
                start_line: cs,
                end_line: comment_run_end,
                kind: FoldKind::Comment,
            });
        }

        // Record quoted strings, inline comments & ER cardinality connectors so `bracket_folds` skips braces inside them
        let code_end = find_inline_comment(raw).unwrap_or(raw.len());
        if code_end < raw.len() {
            skip_ranges.push(base + code_end..base + raw.len());
        }
        if let Some((es, ee)) = find_er_connector(&raw[..code_end]) {
            skip_ranges.push(base + es..base + ee);
        }
        let bytes = raw[..code_end].as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'"' {
                let end = scan_quoted_string(bytes, i);
                skip_ranges.push(base + i..base + end);
                i = end;
            } else {
                i += 1;
            }
        }

        // Keyword block folds (`subgraph`/`rect`/`alt`/`loop`/`opt`/`par`/`critical`/`break`/`box` ... `end`)
        if let Some((_, _, word)) = first_word(&raw[..code_end]) {
            if FOLD_OPEN_KEYWORDS.contains(&word) {
                block_stack.push(line.line_num);
            } else if word == "end"
                && let Some(start_line) = block_stack.pop()
                && line.line_num > start_line
            {
                folds.push(Fold {
                    start_line,
                    end_line: line.line_num,
                    kind: FoldKind::Region,
                });
            }
        }
    }

    if let Some(cs) = comment_run_start
        && comment_run_end > cs
    {
        folds.push(Fold {
            start_line: cs,
            end_line: comment_run_end,
            kind: FoldKind::Comment,
        });
    }

    // Brace folds (`ENTITY { ... }`, `class Foo { ... }`, `state Active { ... }`)
    skip_ranges.sort_by_key(|r| r.start);
    folds.extend(bracket_folds(text, b'{', b'}', &skip_ranges));
    folds.sort_by_key(|f| (f.start_line, std::cmp::Reverse(f.end_line)));
    folds
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_tokens(text: &str, tokens: &[Token]) {
        let mut prev_end = 0usize;
        for t in tokens {
            assert!(t.range.start < t.range.end, "empty token: {t:?}");
            assert!(t.range.end <= text.len(), "out of bounds: {t:?}");
            assert!(
                text.is_char_boundary(t.range.start) && text.is_char_boundary(t.range.end),
                "invalid UTF-8 boundary: {t:?}"
            );
            assert!(
                t.range.start >= prev_end,
                "overlapping tokens: prev_end={prev_end}, tok={t:?}"
            );
            prev_end = t.range.end;
        }
    }

    fn find_tok<'a>(text: &'a str, tokens: &[Token], needle: &str) -> Option<Highlight> {
        tokens
            .iter()
            .find(|t| &text[t.range.clone()] == needle)
            .map(|t| t.kind)
    }

    #[test]
    fn sequence_diagram_highlights_outline_and_folds() {
        let src = include_str!("../examples/02-oauth2-sequence.mermaid");
        let tokens = compute_highlights(src);
        assert_valid_tokens(src, &tokens);

        assert_eq!(find_tok(src, &tokens, "sequenceDiagram"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "autonumber"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "actor"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "participant"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "User"), Some(Highlight::Type));
        assert_eq!(find_tok(src, &tokens, "->>"), Some(Highlight::Operator));
        assert_eq!(find_tok(src, &tokens, "-->>"), Some(Highlight::Operator));
        assert_eq!(find_tok(src, &tokens, "rect"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "rgb"), Some(Highlight::FunctionCall));
        assert_eq!(find_tok(src, &tokens, "Note"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "over"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "alt"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "else"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "end"), Some(Highlight::Keyword));
        assert_eq!(
            find_tok(src, &tokens, "Click \"Sign In with GitHub\""),
            Some(Highlight::String)
        );

        let outline = compute_outline(src);
        assert!(outline.iter().any(|s| s.name == "User" && s.detail.as_deref() == Some("Developer")));
        assert!(outline.iter().any(|s| s.name == "IDE"));

        let folds = compute_folding(src);
        assert!(folds.len() >= 2, "expected rect and alt folds, got {folds:?}");
    }

    #[test]
    fn flowchart_highlights_outline_and_folds() {
        let src = include_str!("../examples/01-microservices-architecture.mmd");
        let tokens = compute_highlights(src);
        assert_valid_tokens(src, &tokens);

        assert_eq!(find_tok(src, &tokens, "flowchart"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "LR"), Some(Highlight::Constant));
        assert_eq!(find_tok(src, &tokens, "subgraph"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "Clients"), Some(Highlight::Function));
        assert_eq!(find_tok(src, &tokens, "-->"), Some(Highlight::Operator));
        assert_eq!(find_tok(src, &tokens, "-.->"), Some(Highlight::Operator));
        assert_eq!(find_tok(src, &tokens, "style"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "fill"), Some(Highlight::Property));
        assert_eq!(find_tok(src, &tokens, "#6366f1"), Some(Highlight::Constant));

        let outline = compute_outline(src);
        assert!(outline.iter().any(|s| s.name == "Clients" && s.kind == SymbolKind::Namespace));

        let folds = compute_folding(src);
        assert_eq!(folds.len(), 4, "4 subgraph blocks should fold");
    }

    #[test]
    fn er_diagram_highlights_outline_and_folds() {
        let src = include_str!("../examples/03-ecommerce-erd.mmd");
        let tokens = compute_highlights(src);
        assert_valid_tokens(src, &tokens);

        assert_eq!(find_tok(src, &tokens, "erDiagram"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "||--o{"), Some(Highlight::Operator));
        assert_eq!(find_tok(src, &tokens, "USERS"), Some(Highlight::Type));
        assert_eq!(find_tok(src, &tokens, "uuid"), Some(Highlight::Builtin));
        assert_eq!(find_tok(src, &tokens, "PK"), Some(Highlight::Attribute));
        assert_eq!(find_tok(src, &tokens, "places"), Some(Highlight::String));

        let outline = compute_outline(src);
        assert!(outline.iter().any(|s| s.name == "USERS" && s.kind == SymbolKind::Struct));
        assert!(outline.iter().any(|s| s.name == "email" && s.kind == SymbolKind::Field));

        let folds = compute_folding(src);
        assert_eq!(folds.len(), 7, "7 entity brace blocks should fold");
    }

    #[test]
    fn gantt_highlights_and_outline() {
        let src = include_str!("../examples/04-release-roadmap-gantt.mmd");
        let tokens = compute_highlights(src);
        assert_valid_tokens(src, &tokens);

        assert_eq!(find_tok(src, &tokens, "gantt"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "title"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "dateFormat"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "section"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "done"), Some(Highlight::Keyword));
        assert_eq!(find_tok(src, &tokens, "2026-04-01"), Some(Highlight::Number));
        assert_eq!(find_tok(src, &tokens, "3d"), Some(Highlight::Number));

        let outline = compute_outline(src);
        assert!(outline.iter().any(|s| s.name == "Core Implementation"));
    }

    #[test]
    fn utf8_chinese_and_comments_safe() {
        let src = "%%{init: {'theme': 'dark'}}%%\n%% 中文注释 1\n%% 中文注释 2\nflowchart TD\n    A[\"用户登录\"] -->|\"验证成功\"| B[\"首页\"]\n";
        let tokens = compute_highlights(src);
        assert_valid_tokens(src, &tokens);
        assert_eq!(find_tok(src, &tokens, "%%{init: {'theme': 'dark'}}%%"), Some(Highlight::Macro));
        assert_eq!(find_tok(src, &tokens, "%% 中文注释 1"), Some(Highlight::Comment));
        assert_eq!(find_tok(src, &tokens, "\"用户登录\""), Some(Highlight::String));
        let folds = compute_folding(src);
        assert!(folds.iter().any(|f| f.kind == FoldKind::Comment));
    }
}
