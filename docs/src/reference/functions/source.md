# `source`

Says where the version's source comes from.

```nux
source(url = "https://...")
source(git = "https://...", tag = "v1.2.3")
source(local = "path")
```

| Parameter | Type | Meaning |
| --- | --- | --- |
| `url` | string | A file to download. |
| `git` | string | A git repository to check out. |
| `local` | string | A directory (or file) in the recipe's folder. |
| `tag` | string | With `git`: the tag (or branch) to check out [default: the default branch]. |
| `proxy` | string | An HTTP proxy for the download, such as `"http://proxy:3128"`. |

Give exactly one of `url`, `git` and `local`. A version without `source`
has no source: its commands start in an empty build directory, which suits
recipes that only run `use_host` or write files themselves.

## `url`: download a file

```nux
version("1.7.1");
source(url = "https://github.com/jqlang/jq/releases/download/jq-1.7.1/jq-1.7.1.tar.gz");
bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
```

Nux downloads the file once, into `~/.nux/cache`, and gives its path to the
build in `$NUX_SOURCE_PATH`. It does not unpack it: that is the job of the
build commands, as above.

The first download records the file's checksum in `Nux.lock`. Later
downloads must match it; a file that changed upstream is an error
(`checksum mismatch`), so a build can be reproduced or fails loudly.

## `git`: check out a repository

```nux
source(git = "https://github.com/DaveGamble/cJSON.git", tag = "v1.7.18");
```

Nux checks out `tag` (a tag or a branch; without it, the default branch),
keeps a mirror in `~/.nux/cache`, and builds in a copy of the files, without
history. `Nux.lock` records the commit, so later syncs build the same one.
`$NUX_SOURCE` is the checked-out directory.

## `local`: files next to the recipe

```text
repository/
└── greet/
    ├── greet.nux        source(local = "src")
    └── src/
        └── greet.c
```

```nux
source(local = "src");
```

The path is relative to the folder holding the recipe, and must stay inside
it: no absolute paths, no `..`, and no symbolic links leading out. So a
recipe can only build what ships with it, never other files on your machine.
`"."` is the recipe's folder itself.

The build runs in a copy of the directory. Nux does **not** watch its files:
after changing them, change the version so that Nux rebuilds.

To use a single file of the recipe's folder in the recipe itself, such as a
script or a configuration file, see [`read_file`](read_file.md).

## Errors

| Message | Cause |
| --- | --- |
| `` `source` takes exactly one of `git`, `url` or `local` `` | None of them, or several. |
| `` `tag` can only be used with `git` `` | `tag` with `url` or `local`. |
| `source is already set` | Two `source` calls for one version. |
| `` `local` of `source` must be a path inside the recipe's directory, found `../x` `` | An absolute path, or one with `..`. |
| ``` `src` does not exist next to the recipe (in `...`) ``` | No such file or folder in the recipe's folder. |
| ``` `x` leads outside the recipe's directory ``` | A symbolic link points out of the folder. |

## See also

- [Build environment variables](../build-environment.md): `$NUX_SOURCE`,
  `$NUX_SOURCE_PATH`
- [Lesson 5: Packaging real software](../../lessons/05-packaging-real-software.md)
