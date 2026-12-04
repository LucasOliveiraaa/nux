# `meson`

Sets up, compiles and installs a Meson project.

```nux
meson(build_type = "release", build_dir = "build",
      options = [], dir = ".", prefix = "$NUX_PREFIX", jobs = $NUX_JOBS, env = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `build_type` | string | `"release"` | `--buildtype`: `"release"`, `"debug"`, `"debugoptimized"`... |
| `build_dir` | string | `"build"` | Where Meson builds, relative to the build directory. |

Plus the [arguments every helper takes](README.md#arguments-every-helper-takes);
`options` go to `meson setup`.

## Commands

```nux
meson(build_type = "debug", build_dir = "out", dir = "src", jobs = 2);
```

```sh
meson setup out src "--prefix=$NUX_PREFIX" --buildtype=debug
meson compile -C out -j 2
meson install -C out
```

Meson needs Ninja on the `PATH`. Dependencies' libraries are found through
`PKG_CONFIG_PATH` and `CMAKE_PREFIX_PATH`.

## Example

```nux
program fribidi {
    version("1.0.16");
    source(url = "https://github.com/fribidi/fribidi/releases/download/v1.0.16/fribidi-1.0.16.tar.xz");
    bash { tar -xJf $NUX_SOURCE_PATH --strip-components=1 }
    meson(options = ["-Ddocs=false", "-Dlibdir=lib"]);
    export_lib("fribidi", include = "include/fribidi");
}
```
