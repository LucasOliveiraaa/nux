# `exec`

Runs a program while the recipe is read, and returns what it printed.

```nux
exec(program, args = [])
```

| Parameter | Type | Default | Meaning |
| --- | --- | --- | --- |
| `program` | string | | The program: a name looked up on the `PATH`, or a path. |
| `args` | list of strings | `[]` | Its arguments, passed as they are (no shell). |

Returns an object:

| Field | Type | Value |
| --- | --- | --- |
| `stdout` | string | What it printed on standard output. |
| `stderr` | string | What it printed on standard error. |
| `status` | number | The exit code; `128 + N` when signal `N` ended it. |
| `success` | boolean | `true` when the exit code is 0. |

## Example

```nux
let kernel = trim(exec("uname", ["-r"]).stdout);

let ssl = exec("pkg-config", ["--exists", "openssl"]);
if !ssl.success {
    add_dependency(openssl);
}
```

Arguments are not interpreted by a shell: no globbing, no `$VAR`, no
splitting on spaces. To run a shell command, run the shell:
`exec("sh", ["-c", "ls | wc -l"])`.

## Use it to ask, not to build

Recipes are read every time Nux runs, `nux status` included, and `exec`
runs **outside the sandbox**, with no prompt. So keep it to quick questions
about the machine. Anything that builds or changes files belongs in
[`bash`](bash.md) blocks and helpers.

## Errors

| Message | Cause |
| --- | --- |
| `` `exec` needs a program to run `` | An empty `program`. |
| ``cannot run `x`: No such file or directory`` | The program could not start. A program that starts and fails is not an error: check `success`. |

## See also

- [`trim`](trim.md), [`host_bin`](host_bin.md)
