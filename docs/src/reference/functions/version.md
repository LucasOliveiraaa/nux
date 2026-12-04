# `version`

Starts a version of the program. Everything that follows, up to the next
`version` call or the end of the recipe, describes this version.

```nux
version(version)
```

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `version` | string | yes | The version number, such as `"1.2.3"`. |

## Description

A recipe declares one or more versions. Environments then choose one with a
[version requirement](../version-requirements.md): `"latest"`, `"^1.2"`,
`">=2, <3"`...

Each version has its own source, dependencies, commands and links. Nothing
carries over from one version to the next, so a recipe with several
versions repeats what they share, or keeps it in a variable:

```nux
program lua {
    let mirror = "https://www.lua.org/ftp";

    version("5.4.7");
    source(url = "${mirror}/lua-5.4.7.tar.gz");
    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    make(targets = ["all"], prefix_var = "INSTALL_TOP");
    set_bin("bin/lua", name = "lua5.4");

    version("5.3.6");
    source(url = "${mirror}/lua-5.3.6.tar.gz");
    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    make(targets = ["all"], prefix_var = "INSTALL_TOP");
    set_bin("bin/lua", name = "lua5.3");
}
```

## Version numbers

A version is split on `.`, `-` and `+` into parts, compared one by one:

- numeric parts compare as numbers, so `1.10` is newer than `1.9`;
- missing parts count as `0`, so `1.2` and `1.2.0` are the same version;
- a text part comes before a number, so `1.0.rc1` is older than `1.0.0`.

Versions may not be empty, contain spaces, or have empty parts (`1..2`).

## Errors

| Message | Cause |
| --- | --- |
| ``version `1.0` is already declared`` | Two `version` calls with the same number. |
| `` `source` must come after a `version(...)` call `` | A declaration before the first `version`. |
| ``argument `version` of `version` must be a string, found number`` | `version(1.0)` instead of `version("1.0")`. |

## See also

- [Version requirements](../version-requirements.md)
- [Lesson 5: Offer several versions](../../lessons/05-packaging-real-software.md#offer-several-versions)
