# Workspace layout

Everything Nux installs lives in the workspace, `~/.nux` by default (see
`home` in [`config.toml`](configuration.md), and `$NUX_HOME`).

```text
~/.nux/
├── bin/                          your commands: links into packages/
├── packages/<name>/<version>/
│   ├── source/                   the downloaded source (a file or a git checkout)
│   ├── build/                    the scratch copy builds run in; removed after success
│   ├── deps-bin/                 during a build: links to its dependencies' commands
│   ├── install/                  the installation: $NUX_PREFIX
│   │   └── .nux/                 Nux's own: set_bin scripts (bin/), private artifacts (private/)
│   ├── build.log                 the output of the last build
│   └── package.json              records of the source and the installation
├── cache/                        downloads, git mirrors, shared Cargo and Go caches
├── services/logs/                service logs, and the daemon's
├── state/environments/<name>.json  what each environment used at its last sync
└── .lock                         held by the nux command changing the workspace
```

| Path | Removed by |
| --- | --- |
| `packages/.../build/`, `build.log` | `nux clean` (after failed builds) |
| `packages/.../source/` | `nux clean --sources` |
| `cache/` | `nux clean --cache`, `nux reset` (unless `--keep-cache`) |
| versions no environment uses | `nux purge` |
| everything Nux created | `nux reset` |

Put `~/.nux/bin` on your `PATH` to run installed commands by name.

Your settings, the global environment and service files are in the
[configuration directory](configuration.md#where-it-is), never in the
workspace.
