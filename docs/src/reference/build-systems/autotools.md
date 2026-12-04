# `autotools`

Builds a project with a `configure` script: `./configure`, `make`,
`make install`.

```nux
autotools(reconf = false, options = [], dir = ".", prefix = "$NUX_PREFIX", jobs = $NUX_JOBS, env = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `reconf` | boolean | `false` | Run `autoreconf -fi` first, for sources without a `configure` script (often git checkouts). |

Plus the [arguments every helper takes](README.md#arguments-every-helper-takes);
`options` go to `./configure`.

## Commands

```nux
autotools(options = ["--disable-nls"]);
```

```sh
./configure "--prefix=$NUX_PREFIX" --disable-nls
make -C . -j $NUX_JOBS
make -C . install
```

With `reconf = true` and `dir = "src"`:

```sh
cd src && autoreconf -fi
cd src && ./configure "--prefix=$NUX_PREFIX"
make -C src -j $NUX_JOBS
make -C src install
```

## Example

```nux
program jq {
    version("1.7.1");
    source(url = "https://github.com/jqlang/jq/releases/download/jq-1.7.1/jq-1.7.1.tar.gz");
    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    autotools(options = ["--disable-docs", "--with-oniguruma=builtin"]);
    set_bin("bin/jq");
}
```
