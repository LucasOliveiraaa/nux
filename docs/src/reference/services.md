# Services

`nux-serviced` is a service manager that runs in your session, without root:
it starts long-running programs (servers, daemons, watchers) in dependency
order, restarts them when they fail, and keeps their logs. `nux svc`
controls it.

## Where services come from

- **Service files**: `~/.config/nux/services/<name>.toml`, one per
  service, written by you. The file name is the service's name.
- **Recipes**: [`service(...)`](functions/service.md) in the recipe of a
  package an environment uses. `nux sync` records them; a running daemon
  picks them up right away.

A service file overrides a recipe's service of the same name, so you can
change how a packaged service runs.

## Service files

Every key but `exec` is optional; here they are with their defaults:

```toml
# ~/.config/nux/services/web.toml
description = "My web app"
exec = "python3 -m http.server 8000"      # or ["python3", "-m", "http.server", "8000"]
dir = "~"                                 # working directory
env = { PYTHONUNBUFFERED = "1" }
requires = []                             # e.g. ["db"]
after = []
autostart = false
restart = "on-failure"                    # "never", "on-failure" or "always"
restart_delay = 1.0                       # seconds
max_restarts = 5                          # in a row; 0 never gives up
stop_timeout = 10.0                       # seconds before SIGKILL
ready_delay = 0.0                         # seconds before dependents start
```

| Key | Default | Meaning |
| --- | --- | --- |
| `description` | none | Shown by `nux svc list` and `status`. |
| `exec` | | A string runs with `sh -c`; a list is a program and its arguments, run directly. |
| `dir` | your home | The working directory. `~` is your home; relative paths are relative to it. |
| `env` | `{}` | Extra environment variables. |
| `requires` | `[]` | Services that must run first. Starting this one starts them; stopping one of them stops this one first. |
| `after` | `[]` | Services that start first when both start, without being started for this one. |
| `autostart` | `false` | Start whenever the daemon starts, and as soon as the service is added. |
| `restart` | `"on-failure"` | When the process exits: `"never"` restart; restart `"on-failure"` (exit code other than 0, or a signal); or `"always"`. |
| `restart_delay` | `1.0` | Seconds to wait before restarting. |
| `max_restarts` | `5` | Restarts in a row before giving up and marking the service failed; `0` never gives up. A run of at least 10 seconds starts the count again. |
| `stop_timeout` | `10.0` | Seconds to wait after SIGTERM before SIGKILL. |
| `ready_delay` | `0.0` | Seconds to wait after starting before starting the services that need it; it must still be running then. |

Unknown keys are errors, to catch typos. A file that can't be loaded is
skipped, and `nux svc list` shows why.

Service names use letters, digits, `-`, `_`, `.` and `@`, and don't start
with `.` or `-`.

## How services run

Services run as you, **outside the build sandbox**, like programs you start
yourself. Each runs:

- in its own process group: stopping it sends SIGTERM to the group, so its
  children stop too, then SIGKILL after `stop_timeout`;
- with `~/.nux/bin` first on the `PATH`, so programs Nux installed run by
  name;
- with `$NUX_SERVICE` set to its name; recipe services also get
  `$NUX_PREFIX`, and run from their package's install directory;
- with standard input closed, and its output in its log.

## `nux svc`

| Command | Does |
| --- | --- |
| `nux svc list` | Every service, with its state, pid and uptime. |
| `nux svc status <service>` | Everything about one service, and its last log lines. |
| `nux svc start <service>...` | Start services, after what they require. |
| `nux svc stop <service>...` | Stop services, after the running services that require them. |
| `nux svc restart <service>...` | Stop, then start, with the dependents that were running. |
| `nux svc logs <service> [-n <lines>] [-f]` | The last lines of the log (50 by default); `-f` keeps printing new ones. |
| `nux svc reload` | Read the definitions again. |
| `nux svc daemon [--foreground]` | Start the daemon (and its autostart services). |
| `nux svc shutdown` | Stop every service, then the daemon. |

`start` and `restart` start the daemon when it is not running. `list`,
`status` and `logs` work without it, from the definitions and log files.

`start` waits a moment after starting: a service that exits right away is
reported as an error, with a pointer to its logs.

### States

| State | Meaning |
| --- | --- |
| `running` | The process runs. |
| `stopped` | Not running, as asked, or it exited successfully. |
| `stopping` | Asked to stop; waiting for the process to exit. |
| `restarting` | Exited; restarting after `restart_delay`. |
| `failed` | Exited unsuccessfully and won't restart by itself; `status` says why. |

### Changing definitions

`nux svc reload` (or a sync) adds new services, starting those with
`autostart`, and forgets removed ones. A running service keeps the
definition it started with: `list` marks it with `*`, and
`nux svc restart` applies the new one. A removed service that still runs is
forgotten once it stops.

## Logs

Each service logs to `~/.nux/services/logs/<name>.log`: what it prints,
and what the daemon does with it, one timestamped line at a time.

```
2026-11-14 18:03:07 nux| started `sh -c 'python3 -m http.server 8000'` (pid 4242)
2026-11-14 18:03:07 err| Serving HTTP on 0.0.0.0 port 8000 ...
2026-11-14 18:05:12 nux| stopping (SIGTERM)
2026-11-14 18:05:12 nux| killed by signal 15
```

`out|` and `err|` lines come from the service's standard output and error;
`nux|` lines from the daemon. Past 1 MiB, the file becomes `<name>.log.1`,
replacing the previous one.

## The daemon

`nux svc` starts `nux-serviced` in the background when needed. It keeps
running after you close the terminal, until `nux svc shutdown`. Its own log
is `~/.nux/services/logs/daemon.log`.

It listens on `$XDG_RUNTIME_DIR/nux-serviced.sock`, which only you can use
(`$NUX_SERVICED_SOCKET` overrides it). SIGTERM or SIGINT stops it with its
services; SIGHUP reloads the definitions.

To start your services at login, run `nux svc daemon` from your shell's
login script, or `nux svc daemon --foreground` from a systemd user unit:

```ini
# ~/.config/systemd/user/nux-serviced.service
[Unit]
Description=Nux services

[Service]
ExecStart=%h/.local/bin/nux svc daemon --foreground

[Install]
WantedBy=default.target
```

The `nux-serviced` binary is the same daemon on its own, with
`--config-dir`, `--home` and `--socket` options.

## See also

- [Lesson 11: Running services](../lessons/11-running-services.md)
- [`service`](functions/service.md)
