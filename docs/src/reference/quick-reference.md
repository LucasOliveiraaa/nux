# Quick reference

Everything on one page, each entry linking to its full description.

## Commands

| Command | Does |
| --- | --- |
| [`nux init [dir]`](commands.md#nux-init) | Create an environment with a starter recipe. |
| [`nux sync`](commands.md#nux-sync) | Build and link everything the environment asks for. |
| [`nux status`](commands.md#nux-status) | Show what is requested, installed and pending. |
| [`nux install <pkg>[@req]...`](commands.md#nux-install) | Add packages to the environment and sync. |
| [`nux remove <pkg>...`](commands.md#nux-remove) | Take packages out of the environment and sync. |
| [`nux clean`](commands.md#nux-clean) | Remove build leftovers. |
| [`nux purge`](commands.md#nux-purge) | Remove versions no environment uses. |
| [`nux reset`](commands.md#nux-reset) | Remove everything Nux installed. |
| [`nux svc <subcommand>`](services.md#nux-svc) | Run and supervise services. |
| `nux help [command]` | List commands, or explain one. |

Options: `-e <path>` (this environment), `-g` (the global one), `-y` (don't
ask), `--allow-unsafe` (run `unsafe bash` without asking), `--wait`,
`--dry-run`, `--locked`. See [common options](commands.md#common-options).

## Version requirements

`latest`, `1.2.3`, `^1.2.3`, `~1.2.3`, `>=1.2`, `<2`, `>=1.2, <2`. See
[version requirements](version-requirements.md).

## Files

| File | Holds |
| --- | --- |
| [`Nux.toml`](environment-file.md) | An environment: `[environment]`, `[packages]`, `[[repository]]`. |
| [`Nux.lock`](environment-file.md#nuxlock) | The exact versions and sources an environment used. |
| [`~/.config/nux/config.toml`](configuration.md) | Settings: `[nux]`, `[[repository]]`, `[sandbox]`. |
| [`~/.config/nux/services/*.toml`](services.md#service-files) | Service files. |
| [`~/.nux/`](workspace-layout.md) | The workspace: commands, packages, caches, logs. |

## A recipe

```nux
program name {
    let release = "1.2.3";
    version(release);
    source(url = "https://example.com/name-${release}.tar.gz");
    add_dependency(zlib, "^1.3");

    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    autotools(options = ["--disable-docs"]);

    set_bin("bin/name");
    export_lib("name");
}
```

### Functions

| Function | Purpose |
| --- | --- |
| [`version("1.2.3")`](functions/version.md) | Start a version. What follows describes it. |
| [`source(url = ...)`](functions/source.md) | Download a file, in `$NUX_SOURCE_PATH`. Also `git` (+ `tag`), `local` (in the recipe's folder), `proxy`. |
| [`add_dependency(name, "req")`](functions/add_dependency.md) | Need another package (default `latest`). |
| [`bash { ... }`](functions/bash.md) | Build commands, one per line, in the sandbox. |
| [`unsafe bash { ... }`](functions/bash.md#unsafe-bash) | Commands outside the sandbox, after you type `yes`. |
| [`set_bin("bin/x", name = "x2")`](functions/set_bin.md) | The program to link in `~/.nux/bin`. |
| [`set_bin(script = "...", name = "x")`](functions/set_bin.md#scripts) | A shell script as the program. |
| [`private_artifact("dir")`](functions/private_artifact.md) | Keep a built file or folder, not as a command; returns its path. |
| [`export_lib("x", lib = "lib", include = "include")`](functions/export_lib.md) | A library for dependents. |
| [`use_host("x")`](functions/use_host.md) | This version is the machine's `x`; nothing is built. |
| [`service("name", exec = "...")`](functions/service.md) | A service for `nux svc`. |
| [`host_version("x")`](functions/host_version.md) | The version `x --version` prints, or `null`. |
| [`host_bin("x")`](functions/host_bin.md) | The path of `x` on the `PATH`, or `null`. |
| [`exec("prog", ["arg"])`](functions/exec.md) | `.stdout`, `.stderr`, `.status`, `.success`. |
| [`read_file("file")`](functions/read_file.md) | A file of the recipe's folder, as a string. |
| [`trim(text)`](functions/trim.md), [`print(value)`](functions/print.md) | Trim whitespace; print while reading. |

### Build-system helpers

| Helper | Own arguments |
| --- | --- |
| [`autotools()`](build-systems/autotools.md) | `reconf` |
| [`cmake()`](build-systems/cmake.md) | `build_type`, `build_dir`, `generator` |
| [`meson()`](build-systems/meson.md) | `build_type`, `build_dir` |
| [`make()`](build-systems/make.md) | `targets`, `install`, `prefix_var` |
| [`cargo()`](build-systems/cargo.md) | `features`, `locked` |
| [`go()`](build-systems/go.md) | `packages`, `ldflags` |

All take [`options`, `dir`, `prefix`, `jobs` and `env`](build-systems/README.md#arguments-every-helper-takes).

### Language

```nux
let x = "a";  x = "b";                    // variables
"value: ${x}"                             // interpolation (plain names only)
"""
    multi-line text, dedented              // text block
    """
if x == "b" && !done { } else if y { } else { }
while i < 3 { i = i + 1; }
return;                                   // stop reading the recipe
// comment    /* comment */
```

See [the recipe language](language.md).

### In build commands

`$NUX_PREFIX`, `$NUX_SOURCE`, `$NUX_SOURCE_PATH`, `$NUX_BUILD`, `$NUX_JOBS`,
`$NUX_DEP_<NAME>`, `$CPPFLAGS`, `$LDFLAGS`; dependencies' commands on the
`PATH`. See [build environment variables](build-environment.md).
