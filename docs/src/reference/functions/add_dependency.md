# `add_dependency`

Declares that this version needs another package. Nux builds the dependency
first and makes it visible to the build.

```nux
add_dependency(name, version = "latest", type = "build")
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `name` | string or bare name | | The package needed. |
| `version` | string | `"latest"` | A [version requirement](../version-requirements.md). |
| `type` | string | `"build"` | `"build"` or `"runtime"`. |

## Description

```nux
program pretty {
    version("1.0.0");
    source(local = "src");
    add_dependency(cjson, "^1.7");
    add_dependency(lua, "^5.3");
    bash { cc main.c -lcjson -o $NUX_PREFIX/bin/pretty }
    set_bin("bin/pretty");
}
```

The name can be written without quotes, as above. That only works for names
that are not also variables: when a variable `cjson` exists, `cjson` means
its value. Quote the name (`"cjson"`) to be sure.

Nux resolves every dependency, picks one version that satisfies all the
requirements on it, and builds the packages in order. While building, the
dependency's programs are on the `PATH` (its command under the name it gets
in `~/.nux/bin`, even before that link exists), its libraries are in the compiler
and linker search paths, and its install directory is in
`$NUX_DEP_<NAME>`. See [build environment variables](../build-environment.md).

When the requirement matches a version the host provides (see
[`use_host`](use_host.md)), that version is preferred: nothing is built.

`type = "runtime"` is accepted and recorded, but for now behaves like
`"build"`: the dependency is built first and visible to the build.

A dependency changing (a new version, a changed recipe) rebuilds every
package that depends on it.

## Errors

| Message | Cause |
| --- | --- |
| ``invalid dependency type `x`; must be `build` or `runtime` `` | Another `type`. |
| ``package `x` is not defined`` | No repository has a recipe for `x` (at sync time). |
| ``no version of `x` satisfies `^2` `` | No declared version matches (at sync time). |

## See also

- [Lesson 6: Dependencies and libraries](../../lessons/06-dependencies-and-libraries.md)
- [`export_lib`](export_lib.md), to provide libraries to dependents
