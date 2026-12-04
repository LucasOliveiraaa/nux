# `cargo`

Builds and installs a Rust program with `cargo install`.

```nux
cargo(features = [], locked = false,
      options = [], dir = ".", prefix = "$NUX_PREFIX", jobs = $NUX_JOBS, env = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `features` | list of strings | `[]` | Cargo features to enable. |
| `locked` | boolean | `false` | Pass `--locked`: use the project's `Cargo.lock` as it is. |

Plus the [arguments every helper takes](README.md#arguments-every-helper-takes);
`options` go to `cargo install`.

## Commands

```nux
cargo(features = ["a", "b"], locked = true, env = ["RUSTFLAGS=-C target-cpu=native"]);
```

```sh
CARGO_TARGET_DIR="$NUX_BUILD/target" RUSTFLAGS="-C target-cpu=native" cargo install --path . --root "$NUX_PREFIX" --jobs $NUX_JOBS --locked --features a,b
```

Build files stay in the build directory (`CARGO_TARGET_DIR`), not in the
source. Executables land in `$NUX_PREFIX/bin`.

Cargo downloads crates during the build, so it needs the network: with
`network = false` in the [sandbox settings](../configuration.md#sandbox),
the build fails. With `shared_caches = true`, builds share Cargo's download
cache instead of starting from an empty one.

## Example

```nux
program ripgrep {
    version("14.1.1");
    source(git = "https://github.com/BurntSushi/ripgrep.git", tag = "14.1.1");
    cargo(locked = true);
    set_bin("bin/rg");
}
```
