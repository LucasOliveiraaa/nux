# `cmake`

Configures, builds and installs a CMake project.

```nux
cmake(build_type = "Release", build_dir = "build", generator = <CMake's default>,
      options = [], dir = ".", prefix = "$NUX_PREFIX", jobs = $NUX_JOBS, env = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `build_type` | string | `"Release"` | `CMAKE_BUILD_TYPE`. |
| `build_dir` | string | `"build"` | Where CMake builds, relative to the build directory. |
| `generator` | string | CMake's default | `-G`, such as `"Ninja"`. |

Plus the [arguments every helper takes](README.md#arguments-every-helper-takes);
`options` go to the configure step.

## Commands

```nux
cmake(generator = "Ninja", options = ["-DBUILD_TESTING=OFF"]);
```

```sh
cmake -S . -B build -G Ninja "-DCMAKE_INSTALL_PREFIX=$NUX_PREFIX" -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF
cmake --build build --parallel $NUX_JOBS
cmake --install build
```

## Dependencies

Every dependency's install directory is in `CMAKE_PREFIX_PATH`, so
`find_package` and `find_library` find what dependencies installed.

## Example

```nux
program cjson {
    version("1.7.18");
    source(git = "https://github.com/DaveGamble/cJSON.git", tag = "v1.7.18");
    cmake(options = ["-DENABLE_CJSON_TEST=OFF", "-DCMAKE_INSTALL_LIBDIR=lib"]);
    export_lib("cjson");
}
```

Some projects install libraries into `lib64`; `-DCMAKE_INSTALL_LIBDIR=lib`
keeps them where [`export_lib`](../functions/export_lib.md) looks by default.
