# `export_lib`

Declares that the version provides a library for dependents to compile and
link against.

```nux
export_lib(name, lib = "lib", include = "include")
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `name` | string | | The name the linker uses: `"z"` for `-lz` and `libz.so`. |
| `lib` | string | `"lib"` | The directory with `lib<name>.so` or `lib<name>.a`, relative to the install directory. |
| `include` | string | `"include"` | The header directory, relative to the install directory; `""` for a library without headers. |

## Description

```nux
program cjson {
    version("1.7.18");
    source(git = "https://github.com/DaveGamble/cJSON.git", tag = "v1.7.18");
    cmake(options = ["-DENABLE_CJSON_TEST=OFF", "-DCMAKE_INSTALL_LIBDIR=lib"]);
    export_lib("cjson");
}
```

After the build, Nux checks that the library is there: `lib/` must contain
`libcjson.so` (or a versioned `libcjson.so.1`...) or `libcjson.a`, and
`include/` must exist. Then every package that depends on this one, directly
or not, finds it while building:

- the header directory is in `CPATH` and `CPPFLAGS` (`-I...`);
- the library directory is in `LIBRARY_PATH`, `LD_LIBRARY_PATH` and
  `LDFLAGS` (`-L...`, with an rpath so installed programs find the library
  at run time);
- its `pkgconfig` directories are in `PKG_CONFIG_PATH`;
- its install directory is in `CMAKE_PREFIX_PATH`, for `find_package`.

So a dependent links with a plain `cc main.c -lcjson`. See
[build environment variables](../build-environment.md).

A version can export several libraries, one call each. Some projects
install into `lib64`: either make them use `lib` (as above, for CMake), or
say where they are with `lib = "lib64"`.

## Errors

| Message | Cause |
| --- | --- |
| ``library `x` is already exported`` | Two `export_lib` calls with one name. |
| `` `export_lib` expects a library name such as "z" for libz, found `libz.so` `` | `name` is a file name, not a library name. |
| `` `export_lib` expects a path inside the install prefix, found `...` `` | `lib` or `include` is absolute or uses `..`. |
| ``x 1.0 exports library `x`, but its header directory `include` does not exist`` (at build time) | The build installed no headers there. |

## See also

- [Lesson 6: Dependencies and libraries](../../lessons/06-dependencies-and-libraries.md)
- [`add_dependency`](add_dependency.md)
