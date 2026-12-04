# `trim`

Removes whitespace (spaces, tabs, newlines) from both ends of a string.

```nux
trim(text)
```

| Parameter | Type | Meaning |
| --- | --- | --- |
| `text` | string | The text to trim. |

Returns a string.

```nux
let kernel = trim(exec("uname", ["-r"]).stdout);   // without the final newline
```

## See also

- [`exec`](exec.md)
