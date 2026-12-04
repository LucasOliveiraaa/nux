//! Just enough of the POSIX shell grammar to find where the commands of a
//! `bash { ... }` block start and end.
//!
//! A command ends at a newline, unless the newline is:
//! - escaped with a trailing `\` (the line continues);
//! - inside quotes (`'...'`, `"..."`, `` `...` ``), `$(...)` or `${...}`;
//! - inside a compound command: `if ... fi`, `case ... esac`,
//!   `for/while/until ... do ... done`, `{ ...; }` or `( ... )`;
//! - after `&&`, `||` or `|`, which need another command;
//! - followed by here-document bodies (`cat << EOF` ... `EOF`), which
//!   belong to the command that opened them.
//!
//! Commands keep their newlines, so `sh -c` runs multi-line commands as
//! written. Backslash-newline pairs are removed as the shell does, and the
//! indentation that follows is reduced to one space.
//!
//! [`block_end`] finds the `}` closing a block, skipping braces in quotes,
//! comments and here-documents. [`split`] splits a block's body into its
//! commands.

/// A problem in a bash block, at a byte offset in the scanned text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellError {
    pub message: String,
    pub offset: usize,
}

impl ShellError {
    fn new(message: impl Into<String>, offset: usize) -> Self {
        Self {
            message: message.into(),
            offset,
        }
    }
}

/// The byte offset of the `}` that closes the bash block whose body starts
/// at `start` in `text`. `Ok(None)` when nothing closes it.
pub fn block_end(text: &str, start: usize) -> Result<Option<usize>, ShellError> {
    let mut scanner = Scanner::new(text, start, true);
    scanner.run()?;
    let Some(end) = scanner.end else {
        // An open quote or here-document explains a missing `}` best.
        scanner.check_closed()?;
        return Ok(None);
    };
    scanner.check_closed()?;
    Ok(Some(end))
}

/// The commands of a bash block's `body`, dedented, without blank lines.
pub fn split(body: &str) -> Result<Vec<String>, ShellError> {
    let text = dedent(body);
    let mut scanner = Scanner::new(&text, 0, false);
    scanner.run()?;
    scanner.check_closed()?;
    scanner.finish_command();
    Ok(scanner.commands)
}

/// Removes the indentation every non-blank line shares.
fn dedent(text: &str) -> String {
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let common = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| &l[..indent(l)])
        .reduce(|a, b| {
            let shared = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
            &a[..shared]
        })
        .unwrap_or("");
    text.split('\n')
        .map(|line| {
            line.strip_prefix(common)
                .unwrap_or(line.trim_start_matches([' ', '\t']))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Single,
    Double,
    Backtick,
    /// `$(`, closed by `)`.
    Subst,
    /// `${`, closed by `}`.
    Param,
    /// A subshell `(`, closed by `)`.
    Paren,
    If,
    Case,
    Do,
    /// A group `{`, closed by `}` in command position.
    Brace,
}

impl Ctx {
    fn describe(self) -> &'static str {
        match self {
            Ctx::Single => "`'` has no closing `'`",
            Ctx::Double => "`\"` has no closing `\"`",
            Ctx::Backtick => "`` ` `` has no closing `` ` ``",
            Ctx::Subst => "`$(` has no closing `)`",
            Ctx::Param => "`${` has no closing `}`",
            Ctx::Paren => "`(` has no closing `)`",
            Ctx::If => "`if` has no closing `fi`",
            Ctx::Case => "`case` has no closing `esac`",
            Ctx::Do => "`do` has no closing `done`",
            Ctx::Brace => "`{` has no closing `}`",
        }
    }
}

struct Heredoc {
    delimiter: String,
    strip_tabs: bool,
    offset: usize,
}

struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    i: usize,
    /// Finding a block's end: stop at its closing `}`.
    block: bool,
    end: Option<usize>,
    stack: Vec<(Ctx, usize)>,
    /// Unquoted `{` that are not groups (brace expansion), not yet closed.
    loose_braces: usize,
    heredocs: Vec<Heredoc>,
    /// The next word is a command name, so it may be a reserved word.
    command_start: bool,
    /// The line so far ends with `&&`, `||` or `|`.
    continued: bool,
    /// The offset of the operator in `continued`.
    continued_at: usize,
    out: String,
    commands: Vec<String>,
}

/// Bytes that end an unquoted word.
fn ends_word(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t'
            | b'\n'
            | b';'
            | b'&'
            | b'|'
            | b'('
            | b')'
            | b'<'
            | b'>'
            | b'\''
            | b'"'
            | b'`'
            | b'\\'
            | b'$'
            | b'{'
            | b'}'
    )
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str, start: usize, block: bool) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            i: start,
            block,
            end: None,
            stack: Vec::new(),
            loose_braces: 0,
            heredocs: Vec::new(),
            command_start: true,
            continued: false,
            continued_at: 0,
            out: String::new(),
            commands: Vec::new(),
        }
    }

    fn peek(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.i + ahead).copied()
    }

    fn top(&self) -> Option<Ctx> {
        self.stack.last().map(|(ctx, _)| *ctx)
    }

    /// Copies `len` bytes to the output and moves past them.
    fn take(&mut self, len: usize) {
        let end = (self.i + len).min(self.bytes.len());
        if !self.block {
            self.out.push_str(&self.text[self.i..end]);
        }
        self.i = end;
    }

    /// Copies one character (which may take several bytes).
    fn take_char(&mut self) {
        let len = self.text[self.i..].chars().next().map_or(1, char::len_utf8);
        self.take(len);
    }

    /// Copies a backslash and the character it escapes.
    fn take_escape(&mut self) {
        self.take(1);
        if self.i < self.bytes.len() {
            self.take_char();
        }
    }

    fn token(&mut self) {
        self.continued = false;
    }

    fn run(&mut self) -> Result<(), ShellError> {
        while self.i < self.bytes.len() {
            match self.top() {
                Some(Ctx::Single) => self.single(),
                Some(Ctx::Double) => self.double(),
                Some(Ctx::Backtick) => self.backtick(),
                _ => {
                    self.normal()?;
                    if self.end.is_some() {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    fn single(&mut self) {
        if self.bytes[self.i] == b'\'' {
            self.stack.pop();
        }
        self.take_char();
    }

    fn double(&mut self) {
        match self.bytes[self.i] {
            b'\\' => self.take_escape(),
            b'"' => {
                self.stack.pop();
                self.take(1);
            }
            b'`' => {
                self.stack.push((Ctx::Backtick, self.i));
                self.take(1);
            }
            b'$' if self.peek(1) == Some(b'(') => {
                self.stack.push((Ctx::Subst, self.i));
                self.command_start = true;
                self.take(2);
            }
            b'$' if self.peek(1) == Some(b'{') => {
                self.stack.push((Ctx::Param, self.i));
                self.take(2);
            }
            _ => self.take_char(),
        }
    }

    fn backtick(&mut self) {
        match self.bytes[self.i] {
            b'\\' => self.take_escape(),
            b'`' => {
                self.stack.pop();
                self.take(1);
            }
            _ => self.take_char(),
        }
    }

    fn normal(&mut self) -> Result<(), ShellError> {
        let at = self.i;
        let b = self.bytes[at];
        match b {
            b'\\' if self.peek(1) == Some(b'\n') => {
                // A line continuation: the shell joins the lines.
                self.i += 2;
                let rest = &self.bytes[self.i..];
                let indent = rest
                    .iter()
                    .take_while(|c| matches!(c, b' ' | b'\t'))
                    .count();
                self.i += indent;
                if indent > 0 && !self.block && !self.out.ends_with([' ', '\t']) {
                    self.out.push(' ');
                }
            }
            b'\\' => {
                self.token();
                self.command_start = false;
                self.take_escape();
            }
            b'\'' | b'"' | b'`' => {
                self.token();
                self.command_start = false;
                let ctx = match b {
                    b'\'' => Ctx::Single,
                    b'"' => Ctx::Double,
                    _ => Ctx::Backtick,
                };
                self.stack.push((ctx, at));
                self.take(1);
            }
            b'#' if at == 0
                || matches!(
                    self.bytes[at - 1],
                    b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'(' | b')'
                ) =>
            {
                // A comment, to the end of the line.
                let len = self.text[at..].find('\n').unwrap_or(self.text.len() - at);
                self.take(len);
            }
            b'$' => {
                self.token();
                self.command_start = false;
                match self.peek(1) {
                    Some(b'(') => {
                        self.stack.push((Ctx::Subst, at));
                        self.command_start = true;
                        self.take(2);
                    }
                    Some(b'{') => {
                        self.stack.push((Ctx::Param, at));
                        self.take(2);
                    }
                    _ => self.take(1),
                }
            }
            b'(' => {
                self.token();
                if self.top() != Some(Ctx::Case) {
                    self.stack.push((Ctx::Paren, at));
                }
                self.command_start = true;
                self.take(1);
            }
            b')' => {
                self.token();
                match self.top() {
                    // The end of a `case` pattern; a command follows.
                    Some(Ctx::Case) => self.command_start = true,
                    Some(Ctx::Paren) => {
                        self.stack.pop();
                        self.command_start = true;
                    }
                    Some(Ctx::Subst) => {
                        self.stack.pop();
                        self.command_start = false;
                    }
                    _ => self.command_start = false,
                }
                self.take(1);
            }
            b';' | b'&' | b'|' => {
                let two = &self.bytes[at..(at + 2).min(self.bytes.len())];
                let len = match two {
                    b";;" | b";&" | b"&&" | b"||" | b"|&" => 2,
                    _ => 1,
                };
                let op = &self.bytes[at..at + len];
                self.continued = matches!(op, b"&&" | b"||" | b"|" | b"|&");
                self.continued_at = at;
                self.command_start = true;
                self.take(len);
            }
            b'<' => {
                self.token();
                self.command_start = false;
                if self.text[at..].starts_with("<<<") {
                    self.take(3);
                } else if self.text[at..].starts_with("<<") {
                    let strip_tabs = self.text[at..].starts_with("<<-");
                    self.take(if strip_tabs { 3 } else { 2 });
                    self.heredoc(at, strip_tabs)?;
                } else {
                    self.take(if matches!(self.peek(1), Some(b'&' | b'>')) {
                        2
                    } else {
                        1
                    });
                }
            }
            b'>' => {
                self.token();
                self.command_start = false;
                self.take(if matches!(self.peek(1), Some(b'&' | b'|' | b'>')) {
                    2
                } else {
                    1
                });
            }
            b'\n' => self.newline()?,
            b' ' | b'\t' | b'\r' => self.take(1),
            b'{' => {
                self.token();
                let group =
                    self.command_start && matches!(self.peek(1), Some(b' ' | b'\t' | b'\n') | None);
                if group {
                    self.stack.push((Ctx::Brace, at));
                } else {
                    self.loose_braces += 1;
                    self.command_start = false;
                }
                self.take(1);
            }
            b'}' => {
                self.token();
                match self.top() {
                    Some(Ctx::Param) => {
                        self.stack.pop();
                        self.command_start = false;
                    }
                    Some(Ctx::Brace) if self.command_start => {
                        self.stack.pop();
                        self.command_start = false;
                    }
                    _ if self.loose_braces > 0 => {
                        self.loose_braces -= 1;
                        self.command_start = false;
                    }
                    _ if self.block => {
                        self.end = Some(at);
                        return Ok(());
                    }
                    _ => self.command_start = false,
                }
                self.take(1);
            }
            _ => self.word(),
        }
        Ok(())
    }

    /// A plain word: a reserved word in command position opens or closes a
    /// compound command.
    fn word(&mut self) {
        self.token();
        let start = self.i;
        let mut end = start;
        while end < self.bytes.len() && !ends_word(self.bytes[end]) {
            end += 1;
        }
        if end == start {
            // A byte `ends_word` lets through nowhere: copy it.
            self.take_char();
            return;
        }
        let word = &self.text[start..end];
        // A word continuing into quotes or expansions is no reserved word.
        let whole = self
            .bytes
            .get(end)
            .is_none_or(|b| matches!(b, b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b')'));
        let top = self.top();
        let reserved = whole && (self.command_start || (word == "in" && top == Some(Ctx::Case)));
        let mut next_start = false;
        if reserved {
            match word {
                "if" | "while" | "until" | "then" | "else" | "elif" | "!" => next_start = true,
                "do" => {
                    self.stack.push((Ctx::Do, start));
                    next_start = true;
                }
                "in" => next_start = top == Some(Ctx::Case),
                "fi" | "esac" | "done" => {
                    let closes = match word {
                        "fi" => Ctx::If,
                        "esac" => Ctx::Case,
                        _ => Ctx::Do,
                    };
                    if top == Some(closes) {
                        self.stack.pop();
                    }
                }
                _ => {}
            }
            match word {
                "if" => self.stack.push((Ctx::If, start)),
                "case" => self.stack.push((Ctx::Case, start)),
                _ => {}
            }
        }
        self.command_start = next_start;
        self.take(end - start);
    }

    /// After `<<` or `<<-`: the delimiter word. Its body follows the line.
    fn heredoc(&mut self, at: usize, strip_tabs: bool) -> Result<(), ShellError> {
        while matches!(self.peek(0), Some(b' ' | b'\t')) {
            self.take(1);
        }
        let start = self.i;
        let mut delimiter = String::new();
        let mut quote = None;
        while let Some(b) = self.peek(0) {
            match (quote, b) {
                (None, b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b'(' | b')') => {
                    break;
                }
                (None, b'\'' | b'"') => quote = Some(b),
                (Some(q), _) if q == b => quote = None,
                (None, b'\\') => {}
                _ => delimiter.push(b as char),
            }
            self.i += 1;
        }
        if !self.block {
            self.out.push_str(&self.text[start..self.i]);
        }
        if quote.is_some() || delimiter.is_empty() {
            return Err(ShellError::new(
                "a here-document needs a delimiter word after `<<`",
                at,
            ));
        }
        self.heredocs.push(Heredoc {
            delimiter,
            strip_tabs,
            offset: at,
        });
        Ok(())
    }

    fn newline(&mut self) -> Result<(), ShellError> {
        self.take(1);
        // Here-document bodies, verbatim, each up to its delimiter line,
        // which is written unindented so that the shell recognizes it.
        for heredoc in std::mem::take(&mut self.heredocs) {
            loop {
                if self.i >= self.bytes.len() {
                    return Err(ShellError::new(
                        format!(
                            "the here-document has no `{}` line to end it",
                            heredoc.delimiter
                        ),
                        heredoc.offset,
                    ));
                }
                let rest = &self.text[self.i..];
                let len = rest.find('\n').unwrap_or(rest.len());
                let line = &rest[..len];
                let candidate = if heredoc.strip_tabs {
                    line.trim_start_matches('\t')
                } else {
                    line
                };
                let last = (self.i + len + 1).min(self.bytes.len());
                if candidate.trim() == heredoc.delimiter {
                    if !self.block {
                        self.out.push_str(&heredoc.delimiter);
                        self.out.push('\n');
                    }
                    self.i = last;
                    break;
                }
                self.take(last - self.i);
            }
        }
        self.command_start = true;
        if self.stack.is_empty() && !self.continued {
            self.finish_command();
        }
        Ok(())
    }

    /// Ends the command collected so far, if it is not blank.
    fn finish_command(&mut self) {
        let command = self.out.trim();
        if !command.is_empty() {
            self.commands.push(command.to_string());
        }
        self.out.clear();
    }

    /// Fails if a quote, a here-document or a compound command is still open.
    fn check_closed(&self) -> Result<(), ShellError> {
        if let Some(heredoc) = self.heredocs.first() {
            return Err(ShellError::new(
                format!(
                    "the here-document has no `{}` line to end it",
                    heredoc.delimiter
                ),
                heredoc.offset,
            ));
        }
        if let Some((ctx, offset)) = self.stack.first() {
            return Err(ShellError::new(ctx.describe(), *offset));
        }
        if self.continued {
            return Err(ShellError::new(
                "nothing follows this operator: the command is incomplete",
                self.continued_at,
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(body: &str) -> Vec<String> {
        split(body).unwrap_or_else(|e| panic!("{e:?}"))
    }

    #[test]
    fn one_command_per_line() {
        assert_eq!(
            commands("\n    mkdir -p $NUX_PREFIX/bin\n\n    cc a.c -o $NUX_PREFIX/bin/a\n  "),
            ["mkdir -p $NUX_PREFIX/bin", "cc a.c -o $NUX_PREFIX/bin/a"]
        );
        assert_eq!(commands(" make "), ["make"]);
        assert_eq!(commands("\n\n"), Vec::<String>::new());
        // Comments are commands of their own, as they always were.
        assert_eq!(
            commands("# configure\nmake # build it"),
            ["# configure", "make # build it"]
        );
    }

    #[test]
    fn continuations_join_lines_like_the_shell() {
        assert_eq!(
            commands(
                "\n  ./configure \\\n      --prefix=$NUX_PREFIX \\\n      --disable-docs\n  make"
            ),
            ["./configure --prefix=$NUX_PREFIX --disable-docs", "make"]
        );
        // Without indentation, the shell joins the words.
        assert_eq!(commands("CFLAGS=-O\\\n2 make"), ["CFLAGS=-O2 make"]);
        assert_eq!(commands("make CFLAGS=\\\n    -O2"), ["make CFLAGS= -O2"]);
        // Operators at the end of a line continue it.
        assert_eq!(
            commands("cd src &&\n  make |\n  tee log\nnext"),
            ["cd src &&\n  make |\n  tee log", "next"]
        );
    }

    #[test]
    fn quotes_span_lines() {
        assert_eq!(
            commands("echo 'one\n  two' > f\nprintf \"%s\n\" x\necho ok"),
            ["echo 'one\n  two' > f", "printf \"%s\n\" x", "echo ok"]
        );
        assert_eq!(
            commands(r#"echo "a \" b" 'c # d'"#),
            [r#"echo "a \" b" 'c # d'"#]
        );
        // An apostrophe in a comment is no quote.
        assert_eq!(commands("# don't\nls"), ["# don't", "ls"]);
        assert_eq!(
            commands("echo $(printf ')\n')\nls"),
            ["echo $(printf ')\n')", "ls"]
        );
    }

    #[test]
    fn here_documents_belong_to_their_command() {
        let body = "
        cat << EOF > $NUX_PREFIX/config
        name = 'x'
          indented }
        EOF
        cat <<'END' >> f; echo done
        $HOME stays
            END
        ls";
        assert_eq!(
            commands(body),
            [
                "cat << EOF > $NUX_PREFIX/config\nname = 'x'\n  indented }\nEOF",
                "cat <<'END' >> f; echo done\n$HOME stays\nEND",
                "ls",
            ]
        );
        assert_eq!(
            commands("cat <<-A <<B\n\tone\n\tA\ntwo\nB\nls"),
            ["cat <<-A <<B\n\tone\nA\ntwo\nB", "ls"]
        );
        assert_eq!(
            commands("cat <<< 'here string'\nls"),
            ["cat <<< 'here string'", "ls"]
        );
    }

    #[test]
    fn compound_commands_are_one_command() {
        let body = "
        if [ -f Makefile ]; then
            make
        else
            ./build.sh
        fi
        for f in a b; do
            echo $f
        done
        case $x in
            a|b) echo ab ;;
            (c) if true; then echo c; fi ;;
        esac
        build() {
            make \"$@\"
        }
        ( cd src
          make )
        echo fi done esac";
        assert_eq!(
            commands(body),
            [
                "if [ -f Makefile ]; then\n    make\nelse\n    ./build.sh\nfi",
                "for f in a b; do\n    echo $f\ndone",
                "case $x in\n    a|b) echo ab ;;\n    (c) if true; then echo c; fi ;;\nesac",
                "build() {\n    make \"$@\"\n}",
                "( cd src\n  make )",
                "echo fi done esac",
            ]
        );
        // Braces that are no group: expansions and parameters.
        assert_eq!(
            commands("cp file.{c,h} ${NUX_PREFIX}/\necho }{\nls"),
            ["cp file.{c,h} ${NUX_PREFIX}/", "echo }{", "ls"]
        );
    }

    #[test]
    fn the_documented_example_has_five_commands() {
        // docs/src/reference/functions/bash.md, "Where a command ends".
        let body = r#"
    ./configure --prefix=$NUX_PREFIX \
        --disable-docs \
        --enable-static

    if [ -d po ]; then
        make -C po
    fi

    mkdir -p $NUX_PREFIX/etc
    cat << EOF > $NUX_PREFIX/etc/tool.conf
    color = auto
    data = $NUX_PREFIX/share/tool
    EOF

    for page in man/*.1; do
        install -Dm644 $page $NUX_PREFIX/share/man/man1/$(basename $page)
    done
"#;
        let commands = commands(body);
        assert_eq!(commands.len(), 5, "{commands:#?}");
        assert_eq!(
            commands[0],
            "./configure --prefix=$NUX_PREFIX --disable-docs --enable-static"
        );
        assert_eq!(
            commands[3],
            "cat << EOF > $NUX_PREFIX/etc/tool.conf\ncolor = auto\ndata = $NUX_PREFIX/share/tool\nEOF"
        );
    }

    #[test]
    fn unfinished_commands_are_errors() {
        let error = |body: &str| split(body).unwrap_err();
        assert_eq!(
            error("ls\nif true; then\n  make\n"),
            ShellError::new("`if` has no closing `fi`", 3)
        );
        assert_eq!(
            error("echo 'oops\nls"),
            ShellError::new("`'` has no closing `'`", 5)
        );
        assert_eq!(
            error("cat << EOF\nno end"),
            ShellError::new("the here-document has no `EOF` line to end it", 4)
        );
        assert_eq!(
            error("make &&"),
            ShellError::new(
                "nothing follows this operator: the command is incomplete",
                5
            )
        );
        assert_eq!(
            error("cat <<"),
            ShellError::new("a here-document needs a delimiter word after `<<`", 4)
        );
    }

    #[test]
    fn block_ends_skip_quotes_comments_and_here_documents() {
        let text =
            "bash {\n  cat << EOF\n}\nEOF\n  echo '}' # }\n  test -n \"${X}\" && { ls; }\n} after";
        let end = block_end(text, 6).unwrap().unwrap();
        assert_eq!(&text[end..], "} after");
        assert_eq!(block_end("bash { ls", 6), Ok(None));
        assert_eq!(
            block_end("bash { if true; then ls; }", 6),
            Err(ShellError::new("`if` has no closing `fi`", 7))
        );
    }
}
