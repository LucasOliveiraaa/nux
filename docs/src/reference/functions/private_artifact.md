# `private_artifact`

Keeps a file or folder the build produced, without making it a command,
and returns where it will be.

```nux
private_artifact(path)
```

| Parameter | Type | Meaning |
| --- | --- | --- |
| `path` | string | A file or folder in the build directory (`$NUX_BUILD`, where build commands run). |

Returns a string: the absolute path the artifact will have once the
package is installed, `~/.nux/packages/<name>/<version>/install/.nux/private/<path>`.

## Description

A version has one command in `~/.nux/bin`. Often that command is a wrapper
script that sets the program up and then runs the real executable, and the
real executable shouldn't be a command of its own: it would clutter your
commands with a `code-bin` or `real-tool` you never run directly.
`private_artifact` keeps that executable, and the files it needs, out of
sight:

```text
repository/
└── vscode/
    ├── vscode.nux
    └── wrapper.sh
```

```nux
program vscode {
    version("1.95.3");
    source(url = "https://update.code.visualstudio.com/1.95.3/linux-x64/stable");
    bash { tar -xzf $NUX_SOURCE_PATH }

    // The whole extracted application: the executable needs the files
    // next to it.
    let app = private_artifact("VSCode-linux-x64");
    let wrapper = read_file("wrapper.sh");
    set_bin(name = "code", script = """
        export VSCODE_PATH="${app}"
        ${wrapper}
        """);
}
```

with `wrapper.sh`:

```sh
exec "$VSCODE_PATH/code" --disable-telemetry "$@"
```

After the build commands ran, Nux moves `VSCode-linux-x64` from the build
directory to `$NUX_PREFIX/.nux/private/VSCode-linux-x64`. The build
directory is deleted once the package is installed, so what isn't moved
out of it is lost. The install directory stays as long as the package is
installed: `nux clean` never touches it. The only command is `code`,
the wrapper.

The returned path is known while the recipe is read, before anything is
built, so it can go anywhere a string goes: a [script](set_bin.md#scripts)
(even one with its own `#!` line), or a [`service`](service.md) command.
Build commands are the exception. They all run before the move, so they
find the artifact where they made it (`out/tool`), not at the returned path.

## What can be kept

Anything the build commands leave in the build directory: an executable, a
folder with an application and its resources, data files. `path` is
relative to the build directory, and its folders are kept under
`.nux/private/`: `private_artifact("out/tool")` ends up at
`.nux/private/out/tool`.

Files the build already installs in `$NUX_PREFIX` don't need
`private_artifact`. They're kept anyway, and aren't commands unless
`set_bin` names one.

When the source is a single file, such as an AppImage or a binary, it isn't
in the build directory: copy it there first.

```nux
bash { cp $NUX_SOURCE_PATH tool && chmod +x tool }
let tool = private_artifact("tool");
```

## Rules

- `path` must stay in the build directory: absolute paths and `..` are
  refused.
- Each artifact is declared once, and none may be inside another
  (`app` and `app/data`).
- If the build doesn't produce `path`, the build fails and the package
  isn't installed.
- If an installed artifact goes missing, the next sync rebuilds the
  package. Adding, removing or renaming artifacts in the recipe also
  rebuilds it.

## Errors

| Message | Cause |
| --- | --- |
| `` `private_artifact` expects a path inside the build directory, found `../x` `` | An absolute path, an empty one, or one with `..`. |
| ``` `app` is already a private artifact ``` | The same path declared twice. |
| ``` `app/data` overlaps the private artifact `app` ``` | One artifact inside another. |
| ``x 1.0 declares `private_artifact("out/tool")`, but the build left nothing at `out/tool` in its build directory (`...`)`` (at build time) | The build commands didn't create it. |

## See also

- [`set_bin`](set_bin.md#scripts), to install the wrapper as the command
- [`read_file`](read_file.md), to keep the wrapper in a file next to the recipe
- [Lesson 4: a command that is a script](../../lessons/04-your-first-recipe.md)
