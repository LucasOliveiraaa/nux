# Recipe functions

A recipe is a `program` block that calls these functions. Most of them
describe the version declared by the last [`version`](version.md) call,
so they must come after one.

## Describing a version

| Function | Does |
| --- | --- |
| [`version("1.2.3")`](version.md) | Starts a version; what follows describes it. |
| [`source(...)`](source.md) | Where the source comes from: a URL, a git repository or a local directory. |
| [`add_dependency(name, "req")`](add_dependency.md) | Needs another package, built first. |
| [`bash { ... }`](bash.md) | Build commands, run in the sandbox. |
| [`unsafe bash { ... }`](bash.md#unsafe-bash) | Commands run outside the sandbox, after you agree. |
| [`set_bin("bin/x")`](set_bin.md) | The program to link in `~/.nux/bin`. |
| [`set_bin(script = ..., name = "x")`](set_bin.md#scripts) | A shell script to install as the program. |
| [`private_artifact("dir")`](private_artifact.md) | Keeps a built file or folder out of `~/.nux/bin`; returns its path. |
| [`export_lib("x")`](export_lib.md) | A library for dependents to compile against. |
| [`use_host("x")`](use_host.md) | This version is the machine's `x`; nothing is built. |
| [`service("name", exec = ...)`](service.md) | A long-running program for `nux svc` to run. |

The [build-system helpers](../build-systems/README.md) (`autotools`,
`cmake`, `meson`, `make`, `cargo`, `go`) also describe a version: they add
the usual build commands for you.

## Asking questions

These return a value and can be called anywhere, even before `version`:

| Function | Returns |
| --- | --- |
| [`host_bin("x")`](host_bin.md) | The path of `x` on the `PATH`, or `null`. |
| [`host_version("x")`](host_version.md) | The version `x --version` prints, or `null`. |
| [`exec("prog", ["arg"])`](exec.md) | What a program printed and how it exited. |
| [`read_file("file")`](read_file.md) | The contents of a file in the recipe's folder. |
| [`trim(text)`](trim.md) | `text` without surrounding whitespace. |
| [`print(value)`](print.md) | Nothing; prints `value` while the recipe is read. |

The `nux` object also describes the machine: `nux.arch` (`"x86_64"`,
`"aarch64"`...) and `nux.os` (`"linux"`).

## Calling functions

Arguments are positional, named, or both; positional ones come first:

```nux
set_bin("bin/lua", name = "lua5.4");
set_bin(path = "bin/lua", name = "lua5.4");   // the same
```

Each parameter takes one type. Passing another is an error that points at
the argument:

```
error: argument `version` of `version` must be a string, found number
 --> ./repository/greet.nux:2:13
  |
2 |     version(1.0);
  |             ^^^
```

See [the recipe language](../language.md) for values, variables and
control flow.
