# Configuration: `config.toml`

Settings for every environment. Every setting is optional; here they all
are, with their defaults:

```toml
[nux]
home = "~/.nux"               # where Nux installs everything
jobs = 4                      # recipe files read at the same time
parallel_builds = 4           # packages built at the same time

[[repository]]                # searched after an environment's own
path = "~/recipes"

[sandbox]
mode = "auto"                 # "auto", "required" or "off"
network = true
shared_caches = false
```

## Where it is

The configuration directory is `$NUX_CONFIG_DIR` if set, otherwise
`$XDG_CONFIG_HOME/nux`, otherwise `~/.config/nux`. It holds:

| File | Holds |
| --- | --- |
| `config.toml` | These settings. |
| `Nux.toml`, `Nux.lock` | The [global environment](environment-file.md#the-global-environment). |
| `services/*.toml` | [Service files](services.md#service-files). |

## `[nux]`

| Key | Default | Meaning |
| --- | --- | --- |
| `home` | `"~/.nux"` | The workspace. `$NUX_HOME` overrides it for one command. Packages contain absolute paths, so moving it rebuilds them. |
| `jobs` | `4` | Recipe files read at the same time. Raise it if many recipes call `exec`. |
| `parallel_builds` | `4` | Independent packages built at the same time. Each build may use every CPU; lower it if big builds use too much memory. |

## `[[repository]]`

Repositories every environment searches, after its own. `path` is relative
to the configuration directory, or absolute; `~` is your home.

## `[sandbox]`

How build commands are isolated. See
[lesson 9](../lessons/09-configuration-and-sandbox.md#the-build-sandbox).

| Key | Default | Meaning |
| --- | --- | --- |
| `mode` | `"auto"` | `"auto"`: sandbox when the system allows it, otherwise warn and build without. `"required"`: refuse to build without one. `"off"`: never sandbox. |
| `network` | `true` | Whether builds can use the network. Sources declared with `source(...)` still download; builds that fetch their own dependencies (Cargo, Go, pip) fail without it. |
| `shared_caches` | `false` | Share Cargo's and Go's download caches between builds. Faster, but a build could tamper with what later builds get. |

These settings don't affect [`unsafe bash`](functions/bash.md#unsafe-bash)
commands, which always run outside the sandbox, and only with your
agreement.

## Environment variables

| Variable | Meaning |
| --- | --- |
| `NUX_HOME` | The workspace, overriding `home`. |
| `NUX_CONFIG_DIR` | The configuration directory. |
| `XDG_CONFIG_HOME` | The configuration directory's parent, when `NUX_CONFIG_DIR` is not set. |
| `NUX_SERVICED_SOCKET` | Where `nux-serviced` listens (default: `$XDG_RUNTIME_DIR/nux-serviced.sock`). |
