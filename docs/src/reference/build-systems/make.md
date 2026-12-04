# `make`

Builds and installs a project with a plain Makefile.

```nux
make(targets = [], install = "install", prefix_var = "PREFIX",
     options = [], dir = ".", prefix = "$NUX_PREFIX", jobs = $NUX_JOBS, env = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `targets` | list of strings | `[]` | Targets to build; none builds the default target. |
| `install` | string | `"install"` | The install target; `""` skips the install step. |
| `prefix_var` | string | `"PREFIX"` | The Makefile variable for the install directory. |

Plus the [arguments every helper takes](README.md#arguments-every-helper-takes);
`options` are added to both `make` commands (useful for `VAR=value`).

## Commands

```nux
make(targets = ["all"], options = ["V=1"], env = ["CFLAGS=-O2 -g"]);
```

```sh
CFLAGS="-O2 -g" make -C . -j $NUX_JOBS "PREFIX=$NUX_PREFIX" V=1 all
CFLAGS="-O2 -g" make -C . "PREFIX=$NUX_PREFIX" V=1 install
```

Makefiles disagree on what the install directory is called: `PREFIX`,
`prefix`, `INSTALL_TOP`, `DESTDIR`... Check the Makefile and set
`prefix_var`.

## Example

```nux
program lua {
    version("5.4.7");
    source(url = "https://www.lua.org/ftp/lua-5.4.7.tar.gz");
    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    make(targets = ["all"], prefix_var = "INSTALL_TOP");
    set_bin("bin/lua");
}
```
