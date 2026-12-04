# The recipe language

A recipe is a small program. Nux reads it every time it runs (`nux status`
included) to learn which versions exist and how to build them.

```nux
program name {
    // statements
}
```

One file holds one `program`. Its name is the package's name: letters,
digits and `_`.

## Values

| Type | Examples |
| --- | --- |
| string | `"1.2.3"`, `"https://example.com/${name}.tar.gz"`, [text blocks](#text-blocks) `"""..."""` |
| number | `3`, `1.5`, `-2` |
| boolean | `true`, `false` |
| list | `["a", "b"]`, `[]` |
| object | what [`exec`](functions/exec.md) returns, and `nux`; read fields with `.` |
| null | `null`, returned by [`host_bin`](functions/host_bin.md) and others when there is nothing |

## Text blocks

A string between `"""` spans lines, for scripts and small files:

```nux
let config = """
    [server]
    port = 8080
    root = ${HOME}/www
    """;
```

- The line break after the opening `"""` is dropped, and so is the
  indentation the lines share (the closing `"""` line included). The
  closing `"""` on its own line ends the text with a newline.
- Backslashes are plain text: `\n` stays `\n`.
- `${name}` is replaced by recipe variables; any other `${...}`, like
  `${HOME}` above, is left as it is, for the shell or the program that
  reads the text.
- A text block can't contain `"""`.

Text blocks go well with [`set_bin(script = ...)`](functions/set_bin.md#scripts)
and here-documents in [`bash`](functions/bash.md). For longer files, keep
them next to the recipe and use [`read_file`](functions/read_file.md).

## Variables

```nux
let release = "1.2.3";       // declare
release = "1.2.4";           // change
```

A variable declared in a block (`if`, `while`) exists until the end of that
block. Assigning to a variable that was never declared is an error.

## Interpolation

`${name}` inside a string is replaced by the value of the variable `name`:

```nux
let release = "1.2.3";
source(url = "https://example.com/tool-${release}.tar.gz");
```

Only plain names work: `"${nux.arch}"` is not replaced. Copy the field to a
variable first: `let arch = nux.arch;`. In a string, an unknown name is an
error; in a [`bash`](functions/bash.md) block, it is left for the shell.

## Operators

| Operators | Work on | Result |
| --- | --- | --- |
| `+ - * / %` | numbers | number (`/` and `%` by zero are errors) |
| `== !=` | any two values | boolean |
| `< > <= >=` | numbers | boolean |
| `&& \|\|` | booleans | boolean; the right side is only evaluated when needed |
| `!` | a boolean | boolean |
| `-` (prefix) | a number | number |
| `& \|` | two numbers (bitwise) or two booleans | number or boolean |

`+` does not join strings: use interpolation, `"${a}${b}"`. `&&`, `||` and
`!` need real booleans; to test whether a value is empty or `null`, use it
directly as a condition, or compare it: `host != null`.

## Conditions and loops

```nux
if release == "5.4.7" {
    make(targets = ["all"]);
} else if release == "5.3.6" {
    make(targets = ["posix"]);
} else {
    make();
}

let i = 0;
while i < 3 {
    i = i + 1;
}
```

Conditions of `if` and `while` accept any value: `false`, `0`, `""`, `[]`
and `null` are false; everything else is true. So `if host_bin("ninja")`
tests whether Ninja is installed.

## `return`

`return;` stops reading the recipe. What was declared before it is kept:

```nux
let host = host_version("python3");
if host {
    version(host);
    use_host("python3");
    return;              // the built version below is only for machines without Python
}
version("3.12.7");
...
```

## Comments

```nux
// to the end of the line
/* across
   lines */
```

Inside a `bash` block, the body is shell code: use `#` comments there.

## The `nux` object

| Field | Value |
| --- | --- |
| `nux.arch` | The CPU architecture: `"x86_64"`, `"aarch64"`... |
| `nux.os` | The operating system: `"linux"`. |

## Functions

See [recipe functions](functions/README.md) and
[build-system helpers](build-systems/README.md). Calls take positional
arguments, then named ones: `set_bin("bin/lua", name = "lua5.4")`.
