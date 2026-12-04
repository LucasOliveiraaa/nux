# `set_bin`

Names the version's program, so that Nux links it into `~/.nux/bin`; or
gives a shell script for Nux to install as the program.

```nux
set_bin(path, name = <file name of path>)
set_bin(script = "...", name = "...")
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `path` | string | | The executable, relative to the install directory (`$NUX_PREFIX`). |
| `script` | string | | A shell script to install as the program, instead of `path`. |
| `name` | string | the file name of `path` | The name of the link in `~/.nux/bin`. Required with `script`. |

Give exactly one of `path` and `script`.

## Description

```nux
version("5.4.7");
...
set_bin("bin/lua", name = "lua5.4");
```

After the build, Nux checks that `$NUX_PREFIX/bin/lua` exists and is an
executable file, then links it as `~/.nux/bin/lua5.4` once the whole sync
succeeded. Put `~/.nux/bin` on your `PATH` to run it by name.

Without `name`, the link is named after the file: `bin/lua` is linked as
`lua`. Give versions different names when environments should be able to use
several at once, or when a built program should not hide the system's (see
[lesson 7](../../lessons/07-using-the-host.md#offer-the-hosts-version-and-a-built-one)).

A version has at most one `set_bin`. Libraries and tools only used by other
builds need none: dependents find a dependency's programs through its
install directory anyway.

`path` must stay inside the install directory: it cannot be absolute or use
`..`. A link name is one plain file name: no `/`, no spaces or control
characters, not starting with `.`.

When two environments link different packages under the same name, the sync
stops with ``refusing to replace `...` `` instead of replacing the other
link; see [Troubleshooting](../../lessons/10-troubleshooting.md).

## Scripts

When the command is a small shell script (a wrapper that runs a program
with the right options, say), there is nothing to build: give the script
itself, from a file next to the recipe or from a [text block](../language.md#text-blocks):

```nux
program jqp {
    version("1.0.0");
    add_dependency(jq);
    set_bin(name = "jqp", script = """
        exec jq --indent 4 --sort-keys "$@"
        """);
}
```

```nux
set_bin(script = read_file("jqp.sh"), name = "jqp");
```

After the build commands (if any), Nux writes the script to
`$NUX_PREFIX/.nux/bin/<name>`, makes it executable, and links it as
`~/.nux/bin/<name>` like any other command. That folder is Nux's own, so
the script never replaces a file the build installed: a wrapper can have
the same name as the program it wraps, `$NUX_PREFIX/bin/<name>`. The
script runs with `/bin/sh`, and `$NUX_PREFIX` is set to the package's
install directory, so it can reach files the build installed:

```sh
exec "$NUX_PREFIX/libexec/tool" --data "$NUX_PREFIX/share/tool" "$@"
```

A script that starts with its own `#!` line (`#!/usr/bin/env python3`...)
is written exactly as given, without `$NUX_PREFIX`.

The script is part of the recipe: changing it reinstalls the package.

When the program it wraps shouldn't be a command itself, keep it with
[`private_artifact`](private_artifact.md), which returns its path for the
script to use:

```nux
let app = private_artifact("VSCode-linux-x64");
set_bin(name = "code", script = "exec \"${app}/code\" \"$@\"");
```

## Errors

| Message | Cause |
| --- | --- |
| `bin is already set` | Two `set_bin` calls for one version. |
| `` `set_bin` takes exactly one of `path` or `script` `` | Neither, or both. |
| `` `set_bin(script = ...)` needs a `name` for the command `` | `script` without `name`. |
| `` `set_bin` expects a path inside the install prefix, found `/usr/bin/x` `` | An absolute path or one with `..`. |
| ``the link name `a/b` must be a file name, without `/` `` | An invalid `name`. |
| ``x 1.0 declares `set_bin`, but `.../bin/x` does not exist`` (at build time) | The build didn't install the file `path` names. |

## See also

- [`private_artifact`](private_artifact.md), for programs a script runs that shouldn't be commands

- [Lesson 5: Keep both commands: name them](../../lessons/05-packaging-real-software.md#keep-both-commands-name-them)
