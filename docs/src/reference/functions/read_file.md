# `read_file`

Returns the contents of a file in the recipe's folder.

```nux
read_file(path)
```

| Parameter | Type | Meaning |
| --- | --- | --- |
| `path` | string | The file, relative to the folder holding the recipe. |

Returns a string: the file's contents, as they are.

## Description

A recipe can keep files next to it: a wrapper script, a configuration
file, a patch. `read_file` reads them while the recipe is read:

```text
repository/
└── tool/
    ├── tool.nux
    ├── tool.sh
    └── tool.conf
```

```nux
program tool {
    version("2.1.0");
    source(url = "https://example.com/tool-2.1.0.tar.gz");
    bash { tar -xzf $NUX_SOURCE_PATH --strip-components=1 }
    make(prefix_var = "PREFIX");

    let config = read_file("tool.conf");
    bash {
        mkdir -p $NUX_PREFIX/etc
        cat << 'EOF' > $NUX_PREFIX/etc/tool.conf
        ${config}
        EOF
    }

    // The command is a wrapper that passes the configuration.
    set_bin(script = read_file("tool.sh"), name = "tool");
}
```

with `tool.sh`:

```sh
exec "$NUX_PREFIX/bin/tool" --config "$NUX_PREFIX/etc/tool.conf" "$@"
```

The contents are not interpreted: `${...}` in the file stays as it is. They
become part of whatever uses them, so editing the file changes the recipe:
the commands it ends up in, or the script given to `set_bin`, and Nux
rebuilds.

## Only the recipe's own files

`path` is relative to the folder holding the recipe, and must stay inside
it: absolute paths and `..` are refused, and so are symbolic links that
lead out of the folder. A recipe can't read anything else on your machine.
Give each recipe that has files [a folder of its own](../environment-file.md#repository):
Nux finds recipes in subfolders too.

## Errors

| Message | Cause |
| --- | --- |
| `` `path` of `read_file` must be a path inside the recipe's directory, found `../x` `` | An absolute path, or one with `..`. |
| ``` `x` does not exist next to the recipe (in `...`) ``` | No such file in the recipe's folder. |
| ``` `x` leads outside the recipe's directory ``` | A symbolic link points out of the folder. |
| ``` `x` is not a file ``` | `path` is a folder. |
| ``` cannot read `x`: ... ``` | The file is unreadable, or not UTF-8 text. |

## See also

- [`set_bin`](set_bin.md), to install a script as the command
- [`private_artifact`](private_artifact.md), for the program such a script runs
- [Text blocks](../language.md#text-blocks), for short files written in the recipe
