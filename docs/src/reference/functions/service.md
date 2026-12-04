# `service`

Declares a long-running program the package provides (a server, a daemon,
a watcher) for [`nux svc`](../services.md) to run and supervise.

```nux
service(name, exec, description = null, env = [], requires = [], after = [],
        autostart = false, restart = "on-failure")
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `name` | string | | The service's name, used by `nux svc start <name>`. |
| `exec` | string | | The command, run with `sh -c` from the install directory. |
| `description` | string | none | A short description for `nux svc list`. |
| `env` | list of strings | `[]` | Extra environment variables, as `"NAME=value"`. |
| `requires` | list of strings | `[]` | Services that must run first; stopping one of them stops this one. |
| `after` | list of strings | `[]` | Services that start first when both start, without being required. |
| `autostart` | boolean | `false` | Start it whenever `nux-serviced` runs. |
| `restart` | string | `"on-failure"` | `"never"`, `"on-failure"` or `"always"`. |

## Description

```nux
program redis {
    version("7.4.1");
    source(url = "https://download.redis.io/releases/redis-7.4.1.tar.gz");
    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    make(prefix_var = "PREFIX");
    set_bin("bin/redis-server");

    service("redis",
            exec = "$NUX_PREFIX/bin/redis-server --port 6380 --dir $HOME/.local/share/redis",
            description = "Redis on port 6380");
}
```

`service` only declares the service. When an environment that uses the
package is synced, Nux records its services; a running `nux-serviced`
picks them up right away (otherwise, when it starts). Then:

```sh
nux svc start redis
nux svc logs redis -f
```

The command runs **outside the build sandbox**, as you, like any program you
start yourself: it is not part of the build. It runs with:

- the install directory of the package as working directory, and in
  `$NUX_PREFIX`;
- `~/.nux/bin` first on the `PATH`;
- `$NUX_SERVICE` set to the service's name, and the variables from `env`.

`${name}` in `exec` is replaced by recipe variables when the recipe is read,
as in [`bash`](bash.md); `$NUX_PREFIX` and other shell variables are
expanded when the service starts.

Service names are unique across every environment: when two environments
use different versions of a package, the first environment (by name)
provides the service, and `nux svc list` warns about the other.

To change how a packaged service runs (another port, `autostart`, a longer
stop timeout), write a [service file](../services.md#service-files) with
the same name: it replaces the recipe's.

Service names use letters, digits, `-`, `_`, `.` and `@`, and don't start
with `.` or `-`.

## Errors

| Message | Cause |
| --- | --- |
| ``service `x` is already declared`` | Two `service` calls with one name in a version. |
| `` `service` needs a command in `exec` `` | An empty `exec`. |
| ``invalid restart policy `x`; must be `never`, `on-failure` or `always` `` | Another `restart`. |
| `` `env` of `service` expects `NAME=value` strings, found `x` `` | An `env` entry without `=`. |
| ``service `x` cannot depend on itself`` | Its own name in `requires` or `after`. |
| ``invalid service name `x`: ...`` | A name with other characters. |

## See also

- [Services](../services.md): service files, `nux svc`, logs
- [Lesson 11: Running services](../../lessons/11-running-services.md)
