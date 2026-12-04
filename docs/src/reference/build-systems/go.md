# `go`

Builds and installs Go programs with `go install`.

```nux
go(packages = ["."], ldflags = null,
   options = [], dir = ".", prefix = "$NUX_PREFIX", jobs = $NUX_JOBS, env = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `packages` | list of strings | `["."]` | The packages to install, such as `["./cmd/tool"]`. |
| `ldflags` | string | none | `-ldflags`, such as `"-s -w"`. |

Plus the [arguments every helper takes](README.md#arguments-every-helper-takes);
`options` go to `go install`, before the packages.

## Commands

```nux
go(packages = ["./cmd/tool"], ldflags = "-s -w", dir = "src");
```

```sh
cd src && GOBIN="$NUX_PREFIX/bin" GOPATH="$NUX_BUILD/.go" GOCACHE="$NUX_BUILD/.cache/go-build" go install -p $NUX_JOBS -ldflags "-s -w" ./cmd/tool
```

Executables land in `$NUX_PREFIX/bin`. Go's module and build caches stay in
the build directory.

Go downloads modules during the build, so it needs the network: with
`network = false` in the [sandbox settings](../configuration.md#sandbox),
the build fails. With `shared_caches = true`, builds share Go's module
cache.

## Example

```nux
program lazygit {
    version("0.44.1");
    source(git = "https://github.com/jesseduffield/lazygit.git", tag = "v0.44.1");
    go(ldflags = "-s -w");
    set_bin("bin/lazygit");
}
```
