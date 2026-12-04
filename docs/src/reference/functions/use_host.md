# `use_host`

Says that this version is a program the machine already has. Nux never
downloads, builds or links it.

```nux
use_host(name)
```

| Parameter | Type | Meaning |
| --- | --- | --- |
| `name` | string | The program's name on the `PATH`, such as `"python3"`. |

## Description

```nux
program python {
    let host = host_version("python3");
    if host {
        version(host);
        use_host("python3");
        return;
    }
    // Otherwise, build it.
    ...
}
```

The usual pattern asks the machine for the program's version with
[`host_version`](host_version.md), declares a version with that number, and
marks it as provided by the host.

When several versions satisfy a requirement, Nux prefers the one the host
provides, even over a newer one it would have to build. `nux sync` lists
these packages under "provided by the host", with their path.

Dependents of a host-provided version find it as they would without Nux:
it is already on the `PATH`, and the host's compilers find its libraries.
Nux adds nothing to their build environment for it, and links nothing in
`~/.nux/bin`.

Programs Nux installed itself (in `~/.nux`) don't count as the host's.

## Errors

| Message | Cause |
| --- | --- |
| ``the host has no `x` executable; guard this call with `if host_bin("x")` `` | No `x` on the `PATH`. |
| `host is already set` | Two `use_host` calls for one version. |

## See also

- [Lesson 7: Using what your machine has](../../lessons/07-using-the-host.md)
