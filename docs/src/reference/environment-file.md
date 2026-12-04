# Environments: `Nux.toml`

An environment lists the packages to build and where their recipes are.

```toml
[environment]
name = "myproject"            # default: the directory's name

[packages]
jq = "~1.7"
cmake = ">=4, <5"
lua = "latest"

[[repository]]                # searched in order
path = "./recipes"
```

## `[environment]`

| Key | Default | Meaning |
| --- | --- | --- |
| `name` | the directory's name | Identifies the environment in the workspace. Give each environment its own. |

Nux records what each environment uses under its name, so that `nux purge`
keeps it and two environments don't step on each other.

## `[packages]`

Each key is a package name; each value a
[version requirement](version-requirements.md). `nux install` and
`nux remove` edit this table, keeping the rest of the file (comments
included) as it is.

## `[[repository]]`

A directory of recipes: every `*.nux` file in it, subfolders included
(hidden folders like `.git` are skipped, and links to folders aren't
followed). The package name comes from the `program` line, not from the
file name. `path` is relative to `Nux.toml`, or absolute; `~` is your home.

Recipes that use files of their own (a local source, a script for
[`read_file`](functions/read_file.md)) are best kept in a folder each,
since a recipe can only use files in its own folder:

```text
repository/
├── jq.nux
├── greet/
│   ├── greet.nux
│   └── src/greet.c
└── tool/
    ├── tool.nux
    └── tool.sh
```

An environment's repositories are searched first, in order, then those of
[`config.toml`](configuration.md). When several define the same package,
the first one wins.

## `Nux.lock`

Written next to `Nux.toml` by `nux sync`: the exact version of every
package and dependency, and a fingerprint of each source (a checksum for
downloads, a commit for git repositories).

```toml
[[package]]
name = "jq"
version = "1.7.1"
requested = true
source = "url+https://github.com/jqlang/jq/releases/download/jq-1.7.1/jq-1.7.1.tar.gz"
checksum = "sha256:478c9ca129fd2e3443fe27314b455e211e0d8c60bc8ff7df703873deeee580c2"
```

While it exists, versions stay put even when newer ones match, and sources
must match their fingerprint. Commit it with `Nux.toml` to share the exact
environment. `nux sync --locked` builds exactly what it says, and fails if
it would have to change.

## The global environment

`~/.config/nux/Nux.toml` (in the [configuration directory](configuration.md)):
used outside of any environment, or with `-g`. `nux install` creates it when
needed.

## See also

- [Lesson 3: Project environments](../lessons/03-project-environments.md)
