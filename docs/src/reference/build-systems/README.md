# Build-system helpers

Each helper adds the usual configure, build and install commands of one
build system to the current version, as if you had written them in a
[`bash`](../functions/bash.md) block.

| Helper | For projects built with |
| --- | --- |
| [`autotools()`](autotools.md) | `./configure && make && make install` |
| [`cmake()`](cmake.md) | CMake |
| [`meson()`](meson.md) | Meson and Ninja |
| [`make()`](make.md) | A plain Makefile |
| [`cargo()`](cargo.md) | Rust's Cargo |
| [`go()`](go.md) | Go modules |

The helpers use the build tools on your `PATH` (or provided by a
dependency): Nux doesn't install CMake or Cargo for you.

## Arguments every helper takes

All are optional.

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `options` | list of strings | `[]` | Extra arguments for the configure step (or the only step). |
| `dir` | string | `"."` | The project's directory, relative to the build directory. |
| `prefix` | string | `"$NUX_PREFIX"` | Where to install. |
| `jobs` | number | `$NUX_JOBS` | Parallel jobs; a positive whole number. |
| `env` | list of strings | `[]` | `"NAME=value"` variables for every command. |

```nux
cmake(options = ["-DBUILD_TESTING=OFF"]);
autotools(options = ["--disable-docs"], env = ["CFLAGS=-O2"]);
make(dir = "src", jobs = 1);
```

## How the commands run

The commands are ordinary build commands: they run in the sandbox, in the
build directory, with the [build environment](../build-environment.md) of
the dependencies (`CMAKE_PREFIX_PATH`, `PKG_CONFIG_PATH`, `LDFLAGS`...), and
they are logged in `build.log`, where you can read exactly what ran.

Arguments are quoted for the shell, so an option with spaces stays one
argument. Variables like `$NUX_PREFIX` still expand.

A recipe can call several helpers and mix them with `bash` blocks:
everything runs in the order it appears. A typical download unpacks the
source first:

```nux
source(url = "https://example.com/tool-1.0.tar.gz");
bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
autotools();
```

## Errors

| Message | Cause |
| --- | --- |
| `` `jobs` of `cmake` must be a positive whole number `` | `jobs = 0` or `jobs = 1.5`. |
| `` `env` of `make` expects `NAME=value` entries, found `x` `` | An `env` entry that isn't an assignment. |
| `` `options` of `cmake` must be a list of strings, found a number in it `` | A non-string in a list. |
| `` `cmake` must come after a `version(...)` call `` | A helper before the first `version`. |
