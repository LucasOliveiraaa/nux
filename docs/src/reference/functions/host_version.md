# `host_version`

The version of a program on the `PATH`, as it reports it, or `null`.

```nux
host_version(name, flag = "--version")
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `name` | string | | A program name, without `/`. |
| `flag` | string | `"--version"` | The argument that makes it print its version. |

Returns a string such as `"3.13.5"`, or `null`.

## Description

Nux runs `name flag` and returns the first thing that looks like a version
(`N.N`, `N.N.N`...) in what it prints, on standard output or standard
error. It returns `null` if there is no such program, or nothing looks like
a version.

```nux
let host = host_version("python3");        // "3.13.5", or null
let java = host_version("java", "-version");
```

The result is cached while Nux runs, so asking twice is free. Programs Nux
installed itself (in `~/.nux`) are ignored.

## See also

- [`use_host`](use_host.md), [`host_bin`](host_bin.md)
- [Lesson 7: Using what your machine has](../../lessons/07-using-the-host.md)
