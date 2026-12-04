# Lesson 11: Running services

Some programs aren't run once: a web server, a database, a file watcher.
They should keep running, restart if they crash, and leave logs to read.
`nux svc` does that, in your session, without root.

## Your first service

Services are described in small files in `~/.config/nux/services/`, one
per service. Create `~/.config/nux/services/clock.toml`:

```toml
description = "Prints the time every two seconds"
exec = "while true; do date +%T; sleep 2; done"
```

The file name is the service's name: `clock`. `exec` is the command, run
with `sh -c`.

Start it:

```sh
nux svc start clock
```

```
Started nux-serviced (pid 4242); its log is `/home/you/.nux/services/logs/daemon.log`.
Started clock.
```

The first time, `nux svc` starts `nux-serviced`, the daemon that runs and
watches your services. It keeps running in the background, even after you
close the terminal.

## See what runs

```sh
nux svc list
```

```
SERVICE  STATE    PID   UPTIME  DESCRIPTION
clock    running  4250  12.0s   Prints the time every two seconds
```

And read what it printed:

```sh
nux svc logs clock
```

```
2026-11-14 18:03:07 nux| started `sh -c 'while true; do date +%T; sleep 2; done'` (pid 4250)
2026-11-14 18:03:07 out| 18:03:07
2026-11-14 18:03:09 out| 18:03:09
```

`out|` lines are what the service printed, `err|` lines its errors, and
`nux|` lines what the daemon did. `nux svc logs clock -f` keeps printing new
lines until you press Ctrl-C. Logs are kept in
`~/.nux/services/logs/clock.log`.

`nux svc status clock` shows everything about one service: its command,
directory, restart policy, and its last log lines.

## When a service fails

Add a service that crashes, `~/.config/nux/services/flaky.toml`:

```toml
exec = "echo starting; sleep 1; exit 3"
max_restarts = 2
```

```sh
nux svc reload
nux svc start flaky
```

`reload` tells the daemon about the new file. A few seconds later:

```sh
nux svc status flaky
```

```
flaky
  State:     failed for 2.0s
  ...
  Restart:   on-failure (2 restarts so far)
  Last exit: exited with code 3
  Error:     exited with code 3; gave up after 2 restarts in a row
```

By default, a service that exits with an error is restarted after a second
(`restart = "on-failure"`). After `max_restarts` failures in a row (5 by
default), the daemon gives up and marks it `failed`. `restart = "always"`
restarts it even after a clean exit, `restart = "never"` never does.

A service that fails right away is reported by `start` itself, so typos in
`exec` don't go unnoticed.

## Services that need each other

A service can require another. Change `clock.toml` to log to a file, and
add a service that follows that file:

```toml
# ~/.config/nux/services/clock.toml
description = "Writes the time every two seconds"
exec = "while true; do date +%T >> /tmp/clock.txt; sleep 2; done"
```

```toml
# ~/.config/nux/services/follower.toml
exec = "tail -F /tmp/clock.txt"
requires = ["clock"]
```

```sh
nux svc reload
nux svc stop clock
nux svc start follower
```

```
Stopped clock.
Started clock, follower.
```

Starting `follower` started `clock` first. Stopping `clock` stops
`follower` first, since it can't work without it:

```sh
nux svc stop clock
```

```
Stopped follower, clock.
```

`nux svc restart clock` restarts it, and `follower` with it.

(`reload` said `clock` changed: a running service keeps its old command
until it restarts, which is why we stopped it before starting `follower`.)

## Services from recipes

A recipe can declare the services of the program it builds, with
[`service`](../reference/functions/service.md):

```nux
program clockd {
    version("1.0.0");
    bash {
        mkdir -p $NUX_PREFIX/bin
        printf '#!/bin/sh\nwhile true; do date; sleep 5; done\n' > $NUX_PREFIX/bin/clockd
        chmod +x $NUX_PREFIX/bin/clockd
    }
    set_bin("bin/clockd");
    service("clockd", exec = "$NUX_PREFIX/bin/clockd", description = "A packaged clock");
}
```

Request `clockd` in an environment and sync it: a running daemon picks the
service up right away, and the sync says so:

```
Services:
  Added: clockd
```

Then `nux svc start clockd`, like any other. The command runs from the
package's install directory, with `$NUX_PREFIX` pointing at it. To change
how it runs, write `~/.config/nux/services/clockd.toml`: a service file
replaces the recipe's service of the same name.

## Start with your session

`autostart = true` in a service file (or in `service(...)`) starts the
service whenever the daemon starts. `nux svc daemon` starts the daemon
alone, with those services: put it in your shell's login script, or use a
systemd user unit (see the [services reference](../reference/services.md#the-daemon)).

When you're done:

```sh
nux svc shutdown
```

```
Stopped clockd.
nux-serviced exited.
```

That stops every service, then the daemon.

## What you learned

- **Service files** in `~/.config/nux/services/<name>.toml` describe
  services; `exec` is the only required key.
- **`nux svc start`, `stop`, `restart`** control them, starting the daemon
  when needed; **`list`**, **`status`** and **`logs`** show what happens.
- Failing services **restart**, up to `max_restarts` times in a row.
- **`requires`** starts what a service needs first, and stops it after.
- Recipes declare services with **`service(...)`**; a sync makes them
  available.
- **`autostart`** and **`nux svc daemon`** start services with your
  session; **`nux svc shutdown`** stops everything.

The [services reference](../reference/services.md) lists every setting.
