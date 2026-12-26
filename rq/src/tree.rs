//! A RON syntax tree that keeps line spans and comments, which `ron::Value` drops: every hit
//! must carry `path:line` and keep `// [Claude]` draft markers visible.

/// What a node is. A struct has named fields, a tuple has bare elements; either may carry a
/// type or variant name (`Health(...)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Struct,
    Tuple,
    List,
    Map,
    Str,
    Char,
    Num,
    /// A bare word: `true`, `None`, a unit variant like `Hostile`.
    Ident,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    pub end_line: usize,
    /// The source text, `//` or `/* */` included.
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    /// The type or variant name before the brackets, if any.
    pub name: Option<String>,
    /// A field's name, when this node is a struct's field.
    pub key: Option<String>,
    /// First and last line, 1-based. A field starts at its key's line.
    pub span: (usize, usize),
    /// A scalar's value (strings and chars decoded; numbers and idents as written).
    pub text: String,
    /// A map's children alternate key, value.
    pub children: Vec<Node>,
    /// Comments between the previous token and this node.
    pub leading: Vec<Comment>,
    /// A comment on this node's last line, after it.
    pub trailing: Option<Comment>,
    /// Comments after the last child, before the closing bracket.
    pub dangling: Vec<Comment>,
}

#[derive(Debug)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Open(char),
    Close(char),
    Comma,
    Colon,
    Str(String),
    Char(String),
    Num(String),
    Ident(String),
    Comment(String),
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    line: usize,
    end_line: usize,
}

/// Upper bound on any single loop here, so even hostile input terminates.
const MAX_ITERATIONS: usize = 10_000_000;
/// Upper bound on nesting, keeping parser recursion finite.
const MAX_DEPTH: usize = 256;

fn err<T>(line: usize, msg: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError {
        line,
        msg: msg.into(),
    })
}

fn lex(src: &str) -> Result<Vec<Token>, ParseError> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = 1;
    let mut out = Vec::new();
    let mut steps = 0usize;
    while i < c.len() {
        steps += 1;
        if steps > MAX_ITERATIONS {
            return err(line, "document has too many tokens");
        }
        let ch = c[i];
        let start_line = line;
        match ch {
            '\n' => {
                line += 1;
                i += 1;
            }
            _ if ch.is_whitespace() => i += 1,
            '(' | '[' | '{' => {
                out.push(Token {
                    tok: Tok::Open(ch),
                    line,
                    end_line: line,
                });
                i += 1;
            }
            ')' | ']' | '}' => {
                out.push(Token {
                    tok: Tok::Close(ch),
                    line,
                    end_line: line,
                });
                i += 1;
            }
            ',' => {
                out.push(Token {
                    tok: Tok::Comma,
                    line,
                    end_line: line,
                });
                i += 1;
            }
            ':' => {
                out.push(Token {
                    tok: Tok::Colon,
                    line,
                    end_line: line,
                });
                i += 1;
            }
            '/' if c.get(i + 1) == Some(&'/') => {
                let s = i;
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                let text: String = c[s..i].iter().collect();
                out.push(Token {
                    tok: Tok::Comment(text),
                    line,
                    end_line: line,
                });
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                let s = i;
                let mut depth = 0;
                loop {
                    if i >= c.len() {
                        return err(start_line, "unterminated block comment");
                    }
                    if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                        depth += 1;
                        i += 2;
                    } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        if c[i] == '\n' {
                            line += 1;
                        }
                        i += 1;
                    }
                }
                let text: String = c[s..i].iter().collect();
                out.push(Token {
                    tok: Tok::Comment(text),
                    line: start_line,
                    end_line: line,
                });
            }
            // An attribute (`#![enable(...)]`) is not content: read it as a comment.
            '#' => {
                let s = i;
                while i < c.len() && c[i] != ']' {
                    i += 1;
                }
                i += 1;
                let text: String = c[s..i.min(c.len())].iter().collect();
                out.push(Token {
                    tok: Tok::Comment(text),
                    line,
                    end_line: line,
                });
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                loop {
                    let Some(&d) = c.get(i) else {
                        return err(start_line, "unterminated string");
                    };
                    i += 1;
                    match d {
                        '"' => break,
                        '\\' => decode_escape(&c, &mut i, &mut line, &mut s, start_line)?,
                        '\n' => {
                            line += 1;
                            s.push(d);
                        }
                        _ => s.push(d),
                    }
                }
                out.push(Token {
                    tok: Tok::Str(s),
                    line: start_line,
                    end_line: line,
                });
            }
            'r' if matches!(c.get(i + 1), Some('"' | '#')) && raw_string_ahead(&c, i) => {
                i += 1;
                let mut hashes = 0;
                while c.get(i) == Some(&'#') {
                    hashes += 1;
                    i += 1;
                }
                i += 1; // the opening quote
                let mut s = String::new();
                loop {
                    let Some(&d) = c.get(i) else {
                        return err(start_line, "unterminated raw string");
                    };
                    if d == '"' && (0..hashes).all(|k| c.get(i + 1 + k) == Some(&'#')) {
                        i += 1 + hashes;
                        break;
                    }
                    if d == '\n' {
                        line += 1;
                    }
                    s.push(d);
                    i += 1;
                }
                out.push(Token {
                    tok: Tok::Str(s),
                    line: start_line,
                    end_line: line,
                });
            }
            '\'' => {
                i += 1;
                let mut s = String::new();
                loop {
                    let Some(&d) = c.get(i) else {
                        return err(start_line, "unterminated char");
                    };
                    i += 1;
                    match d {
                        '\'' => break,
                        '\\' => decode_escape(&c, &mut i, &mut line, &mut s, start_line)?,
                        _ => s.push(d),
                    }
                }
                out.push(Token {
                    tok: Tok::Char(s),
                    line: start_line,
                    end_line: line,
                });
            }
            _ if ch.is_ascii_digit()
                || ((ch == '-' || ch == '+')
                    && c.get(i + 1)
                        .is_some_and(|n| n.is_alphanumeric() || *n == '.')) =>
            {
                let s = i;
                i += 1;
                while i < c.len() {
                    let d = c[i];
                    let exp_sign = (d == '-' || d == '+')
                        && matches!(c[i - 1], 'e' | 'E')
                        && !c[s..i].iter().any(|x| *x == 'x' || *x == 'X');
                    if d.is_alphanumeric() || d == '.' || d == '_' || exp_sign {
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push(Token {
                    tok: Tok::Num(c[s..i].iter().collect()),
                    line,
                    end_line: line,
                });
            }
            _ if ch.is_alphabetic() || ch == '_' => {
                let s = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
                out.push(Token {
                    tok: Tok::Ident(c[s..i].iter().collect()),
                    line,
                    end_line: line,
                });
            }
            _ => return err(line, format!("unexpected `{ch}`")),
        }
    }
    Ok(out)
}

fn raw_string_ahead(c: &[char], i: usize) -> bool {
    let mut j = i + 1;
    let mut steps = 0usize;
    while c.get(j) == Some(&'#') {
        steps += 1;
        if steps > MAX_ITERATIONS {
            return false;
        }
        j += 1;
    }
    c.get(j) == Some(&'"')
}

/// Decodes the escape after a backslash (`*i` is just past it).
fn decode_escape(
    c: &[char],
    i: &mut usize,
    line: &mut usize,
    out: &mut String,
    start_line: usize,
) -> Result<(), ParseError> {
    let Some(&e) = c.get(*i) else {
        return err(start_line, "unterminated escape");
    };
    *i += 1;
    match e {
        'n' => out.push('\n'),
        'r' => out.push('\r'),
        't' => out.push('\t'),
        '0' => out.push('\0'),
        '\\' | '"' | '\'' => out.push(e),
        'x' => {
            let h: String = c.iter().skip(*i).take(2).collect();
            *i += 2;
            let n = u32::from_str_radix(&h, 16).or_else(|_| err(*line, "bad \\x escape"))?;
            out.push(char::from_u32(n).unwrap_or('\u{fffd}'));
        }
        'u' => {
            if c.get(*i) != Some(&'{') {
                return err(*line, "bad \\u escape");
            }
            *i += 1;
            let mut h = String::new();
            let mut steps = 0usize;
            while let Some(&d) = c.get(*i) {
                steps += 1;
                if steps > MAX_ITERATIONS {
                    return err(*line, "\\u escape is too long");
                }
                *i += 1;
                if d == '}' {
                    break;
                }
                h.push(d);
            }
            let n = u32::from_str_radix(&h, 16).or_else(|_| err(*line, "bad \\u escape"))?;
            out.push(char::from_u32(n).unwrap_or('\u{fffd}'));
        }
        // A backslash before a newline joins the lines and eats the next line's indent.
        '\n' => {
            *line += 1;
            while c.get(*i).is_some_and(|d| d.is_whitespace()) {
                if c[*i] == '\n' {
                    *line += 1;
                }
                *i += 1;
            }
        }
        _ => return err(*line, format!("unknown escape `\\{e}`")),
    }
    Ok(())
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    /// Current recursive nesting depth, bounded by `MAX_DEPTH`.
    depth: usize,
    /// Comments read but not yet given to a node.
    pending: Vec<Comment>,
}

impl Parser {
    /// Moves comment tokens at `pos` into `pending`.
    fn skip_comments(&mut self) {
        let mut steps = 0usize;
        while let Some(Token {
            tok: Tok::Comment(t),
            line,
            end_line,
        }) = self.toks.get(self.pos)
        {
            steps += 1;
            if steps > MAX_ITERATIONS {
                return;
            }
            self.pending.push(Comment {
                line: *line,
                end_line: *end_line,
                text: t.clone(),
            });
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<&Token> {
        self.skip_comments();
        self.toks.get(self.pos)
    }

    /// The token after the next one, ignoring comments, without consuming.
    fn peek2(&mut self) -> Option<&Tok> {
        self.skip_comments();
        self.toks[self.pos + 1..]
            .iter()
            .map(|t| &t.tok)
            .find(|t| !matches!(t, Tok::Comment(_)))
    }

    fn next(&mut self) -> Option<Token> {
        self.skip_comments();
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn last_line(&self) -> usize {
        self.toks
            .get(self.pos.saturating_sub(1))
            .map_or(1, |t| t.end_line)
    }

    fn value(&mut self) -> Result<Node, ParseError> {
        if self.depth >= MAX_DEPTH {
            return err(self.last_line(), "values are nested too deeply");
        }
        self.depth += 1;
        let out = self.value_at_depth();
        self.depth -= 1;
        out
    }

    fn value_at_depth(&mut self) -> Result<Node, ParseError> {
        let Some(t) = self.next() else {
            return err(self.last_line(), "expected a value, found the end");
        };
        let leading = std::mem::take(&mut self.pending);
        let mut node = Node {
            kind: Kind::Ident,
            name: None,
            key: None,
            span: (t.line, t.end_line),
            text: String::new(),
            children: Vec::new(),
            leading,
            trailing: None,
            dangling: Vec::new(),
        };
        match t.tok {
            Tok::Str(s) => {
                node.kind = Kind::Str;
                node.text = s;
            }
            Tok::Char(s) => {
                node.kind = Kind::Char;
                node.text = s;
            }
            Tok::Num(s) => {
                node.kind = Kind::Num;
                node.text = s;
            }
            Tok::Ident(name) => {
                if matches!(self.peek().map(|t| &t.tok), Some(Tok::Open('('))) {
                    self.next();
                    self.paren(&mut node)?;
                    node.name = Some(name);
                } else {
                    node.text = name;
                }
            }
            Tok::Open('(') => self.paren(&mut node)?,
            Tok::Open('[') => self.list(&mut node)?,
            Tok::Open('{') => self.map(&mut node)?,
            other => return err(t.line, format!("expected a value, found {other:?}")),
        }
        Ok(node)
    }

    /// After an element: a comma, then a comment left on the element's last line.
    fn after_element(&mut self, node: &mut Node) {
        // Raw reads, not `peek`: it would swallow the trailing comment into `pending`.
        if matches!(self.toks.get(self.pos).map(|t| &t.tok), Some(Tok::Comma)) {
            self.pos += 1;
        }
        if let Some(Token {
            tok: Tok::Comment(t),
            line,
            end_line,
        }) = self.toks.get(self.pos)
            && *line == node.span.1
        {
            node.trailing = Some(Comment {
                line: *line,
                end_line: *end_line,
                text: t.clone(),
            });
            self.pos += 1;
        }
    }

    fn close(&mut self, node: &mut Node, c: char) -> Result<(), ParseError> {
        match self.next() {
            Some(Token {
                tok: Tok::Close(d),
                end_line,
                ..
            }) if d == c => {
                node.span.1 = end_line;
                node.dangling = std::mem::take(&mut self.pending);
                Ok(())
            }
            Some(t) => err(t.line, format!("expected `{c}`, found {:?}", t.tok)),
            None => err(node.span.0, format!("`{c}` never closed")),
        }
    }

    fn at_close(&mut self, c: char) -> bool {
        matches!(self.peek().map(|t| &t.tok), Some(Tok::Close(d)) if *d == c)
    }

    fn paren(&mut self, node: &mut Node) -> Result<(), ParseError> {
        while !self.at_close(')') {
            let is_field = matches!(self.peek().map(|t| &t.tok), Some(Tok::Ident(_)))
                && matches!(self.peek2(), Some(Tok::Colon));
            let mut child = if is_field {
                let Some(Token {
                    tok: Tok::Ident(k),
                    line,
                    ..
                }) = self.next()
                else {
                    unreachable!("peeked an ident")
                };
                let lead = std::mem::take(&mut self.pending);
                self.next(); // the colon
                let mut v = self.value()?;
                v.key = Some(k);
                v.span.0 = line;
                let mut lead = lead;
                lead.append(&mut v.leading);
                v.leading = lead;
                v
            } else {
                self.value()?
            };
            self.after_element(&mut child);
            node.children.push(child);
        }
        self.close(node, ')')?;
        node.kind = if node.children.iter().any(|c| c.key.is_some()) {
            Kind::Struct
        } else {
            Kind::Tuple
        };
        Ok(())
    }

    fn list(&mut self, node: &mut Node) -> Result<(), ParseError> {
        node.kind = Kind::List;
        while !self.at_close(']') {
            let mut child = self.value()?;
            self.after_element(&mut child);
            node.children.push(child);
        }
        self.close(node, ']')
    }

    fn map(&mut self, node: &mut Node) -> Result<(), ParseError> {
        node.kind = Kind::Map;
        while !self.at_close('}') {
            let key = self.value()?;
            match self.next() {
                Some(Token {
                    tok: Tok::Colon, ..
                }) => {}
                _ => return err(key.span.1, "expected `:` in a map"),
            }
            let mut v = self.value()?;
            self.after_element(&mut v);
            node.children.push(key);
            node.children.push(v);
        }
        self.close(node, '}')
    }
}

/// Parses one RON document.
pub fn parse(src: &str) -> Result<Node, ParseError> {
    let toks = lex(src)?;
    let mut p = Parser {
        toks,
        pos: 0,
        depth: 0,
        pending: Vec::new(),
    };
    let mut root = p.value()?;
    p.after_element(&mut root);
    if let Some(t) = p.next() {
        return err(t.line, format!("trailing {:?} after the value", t.tok));
    }
    root.dangling.append(&mut p.pending);
    Ok(root)
}
