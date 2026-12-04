# Build environment variables

What [`bash`](functions/bash.md) commands and
[build-system helpers](build-systems/README.md) see while a package builds.

## The package

| Variable | Value |
| --- | --- |
| `$NUX_PREFIX` | Where to install this package: `~/.nux/packages/<name>/<version>/install`. |
| `$NUX_SOURCE` | The source directory (a git checkout, a local directory's copy, or the directory holding a download). |
| `$NUX_SOURCE_PATH` | The downloaded file, for `url` sources; the source otherwise. |
| `$NUX_BUILD` | The build directory, where commands run: a fresh copy of the source. |
| `$NUX_JOBS` | How many parallel jobs to use: the number of CPUs. |
| `$NUX_HOME` | The workspace (`~/.nux`). |

## Dependencies

Every dependency, direct or not, contributes:

| Variable | Gets |
| --- | --- |
| `$PATH` | Its [`set_bin`](functions/set_bin.md) command, under its link name, then its `set_bin` directory and its `bin/` directory: every program it installs runs by name. |
| `$NUX_DEP_<NAME>` | Its install directory. The name is upper-cased, other characters become `_`, `+` becomes `X`: `NUX_DEP_ZLIB`, `NUX_DEP_LIBSTDCXX` for `libstdc++`. |
| `$CMAKE_PREFIX_PATH` | Its install directory, for CMake's `find_package`. |

Each library it [exports](functions/export_lib.md) contributes:

| Variable | Gets |
| --- | --- |
| `$CPATH`, `$CPPFLAGS` | The header directory (`-I...` in `CPPFLAGS`). |
| `$LIBRARY_PATH`, `$LD_LIBRARY_PATH` | The library directory. |
| `$LDFLAGS` | `-L...` and an rpath, so installed programs find the library at run time. |
| `$PKG_CONFIG_PATH` | Its `pkgconfig` directories. |

Links in `~/.nux/bin` are only created once the whole sync succeeds, so a
build doesn't rely on them: each build gets its own directory of links to
its dependencies' commands, named as they will be in `~/.nux/bin` (so
`lua5.4` for `set_bin("bin/lua", name = "lua5.4")`). It comes first on the
`PATH` and is removed after the build.

Only declared dependencies (with [`add_dependency`](functions/add_dependency.md))
count, direct or not. Another package the environment requests may not be
built yet. Direct dependencies come before indirect ones in search paths. Versions the
host provides contribute nothing: the host's tools find them already.

## The rest

Commands inherit your environment otherwise, with `~/.nux/bin` and your
`PATH` after the dependencies' directories. In the sandbox, `$HOME` and
`$TMPDIR` are empty private directories, discarded after each command.
