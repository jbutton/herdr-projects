//! How the guard reads a command line (guard.rs): as the shell will, into its simple commands, each as its words. A
//! command substitution (`$(…)` or backquotes, also inside double quotes, `${…}` and a heredoc that is not quoted) is a
//! command of its own, a variable set earlier in the line is read for its value, and what is known only when the line
//! runs (a substitution's output, a variable set elsewhere) is marked UNKNOWN in its word. A heredoc's lines are never
//! commands.
use std::collections::HashMap;
use std::iter::Peekable;
use std::str::Chars;

/// Marks a word that holds what is known only when the line runs: `$x` set elsewhere, `$(…)`'s output. It is followed
/// by how the line wrote it (`$x`, `$(…)`), for the reason the agent reads.
pub const UNKNOWN: char = '\u{3}';
// A variable, until the line's assignments are read (expand): QUOTED or SPLIT (unquoted: a value with spaces is several
// words), its name, END.
const QUOTED: char = '\u{1}';
const SPLIT: char = '\u{4}';
const END: char = '\u{2}';
const FIELD: char = '\u{5}';

/// The simple commands in a command line, each as its words: quotes and backslashes kept to their word; `;`, `&`, `|`,
/// newlines and parentheses between commands; a substitution's commands before the command they are in.
pub fn commands(line: &str) -> Vec<Vec<String>> {
    let mut r = Reader::new(line);
    r.list(None);
    expand(r.out)
}

/// `name=value`, a word that sets a variable: its name and value.
pub fn assignment(w: &str) -> Option<(&str, &str)> {
    let (k, v) = w.split_once('=')?;
    (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit())).then_some((k, v))
}

struct Reader<'a> { chars: Peekable<Chars<'a>>, out: Vec<Vec<String>>, heredocs: Vec<(String, bool, bool)> }

/// The command being read: its words so far, and the word being read.
#[derive(Default)]
struct Cur { words: Vec<String>, word: String, in_word: bool }
impl Cur {
    fn end_word(&mut self) { if self.in_word { self.words.push(std::mem::take(&mut self.word)); self.in_word = false; } }
    fn end(&mut self, out: &mut Vec<Vec<String>>) { self.end_word(); if !self.words.is_empty() { out.push(std::mem::take(&mut self.words)); } }
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self { Reader { chars: text.chars().peekable(), out: vec![], heredocs: vec![] } }

    /// Commands up to `end` (unquoted) or the end of the text.
    fn list(&mut self, end: Option<char>) {
        let mut c = Cur::default();
        while let Some(ch) = self.chars.next() {
            if Some(ch) == end { break; }
            match ch {
                '\'' => { c.in_word = true; for d in self.chars.by_ref() { if d == '\'' { break; } c.word.push(d); } }
                '"' => { c.in_word = true; self.quoted(&mut c.word, Some('"')); }
                '\\' => { c.in_word = true; if let Some(d) = self.chars.next() { if d != '\n' { c.word.push(d); } } }
                '$' => { c.in_word = true; self.dollar(&mut c.word, false); }
                '`' => { c.in_word = true; self.substitution(&mut c.word, '`'); }
                // `<<` opens a heredoc; `<<<`'s word is read as any other.
                '<' if self.chars.peek() == Some(&'<') => {
                    self.chars.next();
                    c.end_word();
                    if self.chars.peek() == Some(&'<') { self.chars.next(); } else { self.heredoc(); }
                }
                '(' => { c.end(&mut self.out); self.list(Some(')')); }
                ';' | '&' | '|' | ')' => c.end(&mut self.out),
                '\n' => { c.end(&mut self.out); self.bodies(); }
                ch if ch.is_whitespace() => c.end_word(),
                ch => { c.in_word = true; c.word.push(ch); }
            }
        }
        c.end(&mut self.out);
    }

    /// The inside of double quotes, up to `close`, or a heredoc's lines (no `close`): only `$`, backquotes and a
    /// backslash before them are the shell's there.
    fn quoted(&mut self, word: &mut String, close: Option<char>) {
        while let Some(d) = self.chars.next() {
            match d {
                d if Some(d) == close => break,
                '\\' => match self.chars.next() {
                    Some('\n') => {}
                    Some(e @ ('$' | '`' | '"' | '\\')) => word.push(e),
                    Some(e) => { word.push('\\'); word.push(e); }
                    None => word.push('\\'),
                },
                '$' => self.dollar(word, true),
                '`' => self.substitution(word, '`'),
                d => word.push(d),
            }
        }
    }

    /// After a `$`: a substitution, a variable, `$'…'` or `$"…"`, or a plain `$`.
    fn dollar(&mut self, word: &mut String, quoted: bool) {
        match self.chars.peek().copied() {
            Some('(') => { self.chars.next(); self.substitution(word, ')'); }
            Some('{') => {
                self.chars.next();
                let (mut text, mut depth) = (String::new(), 1);
                for d in self.chars.by_ref() {
                    if d == '{' { depth += 1; }
                    if d == '}' { depth -= 1; if depth == 0 { break; } }
                    text.push(d);
                }
                let name: String = text.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                if !name.is_empty() && name.len() == text.len() && !name.starts_with(|c: char| c.is_ascii_digit()) { var(word, &name, quoted); return; }
                // `${x:-$(…)}` and its kin: the substitutions in it are commands of the line.
                let mut inner = Reader::new(&text[name.len()..]);
                inner.quoted(&mut String::new(), None);
                self.out.append(&mut inner.out);
                word.push(UNKNOWN);
                word.push_str("${…}");
            }
            Some(c) if c == '_' || c.is_ascii_alphabetic() => {
                let mut name = String::new();
                while let Some(d) = self.chars.next_if(|d| *d == '_' || d.is_ascii_alphanumeric()) { name.push(d); }
                var(word, &name, quoted);
            }
            Some(c) if c.is_ascii_digit() || "@*#?$!-".contains(c) => { self.chars.next(); word.push(UNKNOWN); word.push('$'); word.push(c); }
            // `$'…'`: an escape other than a quote or a backslash is not decoded, and the word is unknown.
            Some('\'') if !quoted => {
                self.chars.next();
                while let Some(d) = self.chars.next() {
                    match d {
                        '\'' => break,
                        '\\' => match self.chars.next() { Some(e @ ('\\' | '\'' | '"')) => word.push(e), Some(_) => word.push(UNKNOWN), None => {} },
                        d => word.push(d),
                    }
                }
            }
            Some('"') if !quoted => { self.chars.next(); self.quoted(word, Some('"')); }
            _ => word.push('$'),
        }
    }

    /// A command substitution, after its `$(` or backquote: its commands are commands of the line, and the word holds
    /// its output.
    fn substitution(&mut self, word: &mut String, end: char) {
        self.list(Some(end));
        word.push(UNKNOWN);
        word.push_str(if end == '`' { "`…`" } else { "$(…)" });
    }

    /// After `<<`: the heredoc's delimiter. Its lines come after the end of this line (bodies).
    fn heredoc(&mut self) {
        let strip = self.chars.next_if_eq(&'-').is_some();
        while self.chars.next_if(|c| *c == ' ' || *c == '\t').is_some() {}
        let (mut delim, mut quoted) = (String::new(), false);
        while let Some(d) = self.chars.next_if(|d| !d.is_whitespace() && !";&|()<>".contains(*d)) {
            match d {
                '\'' | '"' => { quoted = true; for e in self.chars.by_ref() { if e == d { break; } delim.push(e); } }
                '\\' => { quoted = true; if let Some(e) = self.chars.next() { delim.push(e); } }
                d => delim.push(d),
            }
        }
        if !delim.is_empty() { self.heredocs.push((delim, quoted, strip)); }
    }

    /// At the end of a line, the lines of the heredocs it opened, each up to its delimiter: never commands, but the
    /// substitutions of one that is not quoted are. One whose delimiter never comes is read as commands after all, so a
    /// `<<` the shell does not take for a heredoc hides nothing.
    fn bodies(&mut self) {
        for (delim, quoted, strip) in std::mem::take(&mut self.heredocs) {
            let (back, mut body) = (self.chars.clone(), String::new());
            let found = loop {
                if self.chars.peek().is_none() { break false; }
                let line: String = self.chars.by_ref().take_while(|c| *c != '\n').collect();
                if (if strip { line.trim_start_matches('\t') } else { line.as_str() }) == delim { break true; }
                body.push_str(&line);
                body.push('\n');
            };
            if !found { self.chars = back; return; }
            if !quoted {
                let mut inner = Reader::new(&body);
                inner.quoted(&mut String::new(), None);
                self.out.append(&mut inner.out);
            }
        }
    }
}

fn var(word: &mut String, name: &str, quoted: bool) {
    word.push(if quoted { QUOTED } else { SPLIT });
    word.push_str(name);
    word.push(END);
}

/// The commands with their variables read. One set earlier in the line by a command of its own (`x=herdr;`,
/// `export x=…`) is its value; any other is UNKNOWN.
fn expand(raw: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut out = vec![];
    for words in raw {
        if ["export", "local", "declare", "typeset", "readonly"].contains(&words[0].as_str()) || words.iter().all(|w| assignment(w).is_some()) {
            for (k, v) in words.iter().filter_map(|w| assignment(w)) { let v = value(v, &vars, false).join(" "); vars.insert(k.to_string(), v); }
        }
        let words: Vec<String> = words.iter().flat_map(|w| value(w, &vars, true)).collect();
        if !words.is_empty() { out.push(words); }
    }
    out
}

/// One word with its variables read; with `split`, an unquoted one whose value has spaces makes it several words, and
/// one with no value none.
fn value(w: &str, vars: &HashMap<String, String>, split: bool) -> Vec<String> {
    let mut s = String::new();
    let mut chars = w.chars();
    while let Some(c) = chars.next() {
        if c != QUOTED && c != SPLIT { s.push(c); continue; }
        let name: String = chars.by_ref().take_while(|d| *d != END).collect();
        let v = vars.get(&name).cloned().unwrap_or_else(|| format!("{UNKNOWN}${name}"));
        if c == SPLIT && split { s.extend(v.chars().map(|d| if d.is_whitespace() { FIELD } else { d })); } else { s.push_str(&v); }
    }
    if !split || !w.contains(SPLIT) { return vec![s]; }
    s.split(FIELD).filter(|x| !x.is_empty()).map(String::from).collect()
}
