# Commands

```
nux <command> [options]
nux help [command]
```

Every command explains itself: `nux help <command>` or
`nux <command> --help` prints its usage, options and examples.

| Command | Does |
| --- | --- |
| [`nux init [path]`](#nux-init) | Create an environment with a starter recipe. |
| [`nux sync`](#nux-sync) | Build and link everything the environment requests. |
| [`nux status`](#nux-status) | Show what is requested, installed and pending. Changes nothing. |
| [`nux install <pkg>[@req]...`](#nux-install) | Add packages to the environment, then sync. |
| [`nux remove <pkg>...`](#nux-remove) | Take packages out of the environment, then sync. |
| [`nux clean`](#nux-clean) | Remove build leftovers. |
| [`nux purge`](#nux-purge) | Remove versions no environment uses. |
| [`nux reset`](#nux-reset) | Remove everything Nux installed, to start over. |
| [`nux svc <subcommand>`](#nux-svc) | Run and supervise services. |
| `nux help [command]` | List commands, or explain one. |

## Common options

| Option | Meaning | Commands |
| --- | --- | --- |
| `-e <path>`, `--environment <path>` | Use the environment in this file, or in this directory's `Nux.toml`. | sync, status, install, remove |
| `-g`, `--global` | Use the global environment (`~/.config/nux/Nux.toml`). | sync, status, install, remove |
| `-y`, `--yes` | Don't ask for confirmation. | everything that changes things |
| `--allow-unsafe` | Run [`unsafe bash`](functions/bash.md#unsafe-bash) commands without asking. `-y` alone refuses them. | sync, install, remove |
| `--wait` | Wait for another Nux command using the workspace, instead of failing. | everything that changes things |
| `--dry-run` | Only list what would be removed. | clean, purge, reset |
| `-h`, `--help` | Print the command's help. | every command |

### Which environment is used

| You run | Environment used |
| --- | --- |
| `nux sync` in a directory with a `Nux.toml` | That one. |
| `nux sync` in a directory without one | The global environment. |
| `nux sync -e path/to/project` | The one in that directory (or that file). |
| `nux sync -g` | The global environment, wherever you are. |

## `nux init`

```
nux init [path]
```

Creates `path` (default: the current directory) with a `Nux.toml` named
after the directory, requesting `hello`, and a starter recipe in
`repository/hello.nux` that needs no download. An existing `Nux.toml` is
never overwritten.

## `nux sync`

```
nux sync [-e <path> | -g] [-y] [--allow-unsafe] [--locked] [--wait]
```

Resolves the environment, downloads missing sources, builds what is not
installed (each build in the sandbox) and links the executables into
`~/.nux/bin`. It lists what it will do and asks before building.

- Packages with [`unsafe bash`](functions/bash.md#unsafe-bash) commands to
  run are listed, and need a typed `yes`, or `--allow-unsafe`.
- `Nux.lock` is written when the resolution or the sources change.
  `--locked` fails instead: use it in CI.
- A running `nux-serviced` reloads the environment's
  [services](services.md) afterwards.

## `nux status`

```
nux status [-e <path> | -g]
```

Shows the version selected for each requested package and dependency,
whether it is installed, the executable links, whether `Nux.lock` is up to
date, and what `nux sync` would do. Changes nothing.

## `nux install`

```
nux install <package>... [-e <path> | -g] [-y] [--allow-unsafe] [--wait]
```

Adds each package to the environment's `[packages]`, keeping the file's
comments and layout, then syncs. A package is `name` (any version, or the
requirement already there) or `name@requirement`, such as `jq@~1.7` or
`"cmake@>=4, <5"`. `Nux.toml` is only written once the sync goes ahead.
Outside of an environment, packages go to the global one, created if
needed.

## `nux remove`

```
nux remove <package>... [-e <path> | -g] [-y] [--allow-unsafe] [--wait]
```

Removes each package from `[packages]`, then syncs. Its links go, unless
another environment uses the same version. Installations stay;
`nux purge` removes those no environment uses.

## `nux clean`

```
nux clean [--sources] [--cache] [--dry-run] [-y] [--wait]
```

Removes interrupted downloads, build directories of failed builds, build
logs and temporary files. Installed packages are never removed.

| Option | Also removes |
| --- | --- |
| `--sources` | Downloaded sources, and versions that were never installed. |
| `--cache` | The download cache: git mirrors, downloaded files, shared build tool caches. |

## `nux purge`

```
nux purge [--dry-run] [-y] [--wait]
```

Removes the package versions no environment uses any more, the links into
them, and the records of environments whose `Nux.toml` was deleted. What
environments use comes from their last sync.

## `nux reset`

```
nux reset [--keep-cache] [--dry-run] [-y] [--wait]
```

Starts over: removes every installed package and downloaded source, the
links Nux created, the environment records and the download cache
(`--keep-cache` keeps it). Environments, their `Nux.lock` and the
configuration are not touched.

## `nux svc`

```
nux svc list
nux svc status <service>
nux svc start <service>...
nux svc stop <service>...
nux svc restart <service>...
nux svc logs <service> [-n <lines>] [-f]
nux svc reload
nux svc daemon [--foreground]
nux svc shutdown
```

Controls `nux-serviced`, the service manager. See [Services](services.md).

## Exit status

`0` on success; `1` when a command fails, is cancelled at a prompt, or (for
`nux svc`) a service had problems; `2` for a usage error.
