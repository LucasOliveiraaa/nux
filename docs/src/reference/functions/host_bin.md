# `host_bin`

The path of a program on the `PATH`, or `null` when there is none.

```nux
host_bin(name)
```

| Parameter | Type | Meaning |
| --- | --- | --- |
| `name` | string | A program name, without `/`. |

Returns a string, such as `"/usr/bin/gcc"`, or `null`.

## Example

```nux
if host_bin("ninja") {
    cmake(generator = "Ninja");
} else {
    cmake();
}
```

`null` is false in a condition, so `host_bin` doubles as "is it
installed?". Programs Nux installed itself (in `~/.nux`) are ignored, as
are files that aren't executable.

## See also

- [`host_version`](host_version.md), [`use_host`](use_host.md)
