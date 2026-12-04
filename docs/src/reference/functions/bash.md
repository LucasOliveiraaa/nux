# `bash` and `unsafe bash`

Build commands for the current version.

```nux
bash {
    command
    command \
        continued
}

unsafe bash {
    command
}
```

## `bash`

```nux
version("1.0.0");
source(local = "src");
bash {
    mkdir -p $NUX_PREFIX/bin
    cc greet.c -o $NUX_PREFIX/bin/greet
}
```

The block holds shell commands, run with `sh` when the package is built.
They install the package's files into `$NUX_PREFIX`.

### How the commands run

- **Each command runs in its own shell**, so `cd`, `export` or a variable
  set in one is gone in the next. Chain them instead: `cd src && make`.
- **The first failing command stops the build.** Nux shows it with the end
  of its output, and the full output is in `build.log`.
- **Blank lines** are ignored. **`#` comments** are passed to the shell
  (and are part of the build: changing them rebuilds).
- Commands run **in the build directory**, a copy of the source, with the
  [build environment variables](../build-environment.md) set:
  `$NUX_PREFIX`, `$NUX_SOURCE`, `$NUX_JOBS`, and those of dependencies.
- Commands run **in the build sandbox** (see below), with standard input
  closed.

### Where a command ends

Nux reads the block with the shell's grammar: a command usually ends with
its line, but it goes on

- after a **trailing `\`**, which joins the lines as the shell does;
- after a trailing **`&&`, `||` or `|`**, which need another command;
- inside **quotes**, `$( ... )` and `${ ... }`;
- inside **compound commands**: `if ... fi`, `case ... esac`,
  `for`/`while`/`until ... do ... done`, `{ ...; }` groups, `( ... )`
  subshells and function definitions;
- through the bodies of its **here-documents**, up to their delimiter line.

```nux
bash {
    ./configure --prefix=$NUX_PREFIX \
        --disable-docs \
        --enable-static

    if [ -d po ]; then
        make -C po
    fi

    mkdir -p $NUX_PREFIX/etc
    cat << EOF > $NUX_PREFIX/etc/tool.conf
    color = auto
    data = $NUX_PREFIX/share/tool
    EOF

    for page in man/*.1; do
        install -Dm644 $page $NUX_PREFIX/share/man/man1/$(basename $page)
    done
}
```

These are five commands: `./configure`, the `if`, `mkdir`, the `cat` with
its here-document, and the `for` loop. A multi-line command runs as one
script, with its lines as written.

The block's indentation is removed before it runs, so here-documents get
their text without the recipe's indentation, and their delimiter line
(`EOF` above) can be indented like the rest of the block. `<<-` (strip
leading tabs), quoted delimiters (`<< 'EOF'`, no expansion) and several
here-documents on one line work as in the shell.

Mistakes that the shell would only notice when running, Nux reports when
it reads the recipe, pointing at the place:

```
error: `if` has no closing `fi`
 --> ./repository/tool/tool.nux:6:9
  |
6 |         if [ -d po ]; then
  |         ^
```

A recipe can have several `bash` blocks, and mix them with
[build-system helpers](../build-systems/README.md): everything runs in the
order it appears.

### Recipe variables in commands

`${name}` is replaced by the value of the recipe variable `name` when the
recipe is read. Anything else, such as `$NUX_PREFIX`, `${HOME}` or
`$(nproc)`, is left alone for the shell:

```nux
let release = "1.7.1";
version(release);
bash {
    echo "building ${release} into $NUX_PREFIX"
}
```

Here `${release}` becomes `1.7.1`; `$NUX_PREFIX` is expanded by the shell
when the command runs. A `${name}` that is not a recipe variable is also
left for the shell.

The body is raw shell code: braces and quotes inside it are not Nux syntax.
The block ends at the first `}` that closes it outside quotes and comments,
so `echo "}"` is fine.

### The sandbox

Every `bash` command runs in a sandbox. It can read the system (`/usr`,
`/etc`...), write only the build directory and `$NUX_PREFIX`, use the
network (unless turned off), and sees an empty home directory. It cannot
see your files or change anything else. [Lesson 9](../../lessons/09-configuration-and-sandbox.md#the-build-sandbox)
describes it in detail, and [`config.toml`](../configuration.md#sandbox)
how to configure it.

## `unsafe bash`

Some steps really need to reach outside: link a configuration file into
your home, register something with a program you already run, read a file
the sandbox hides. Mark those commands `unsafe`:

```nux
program dotfiles {
    version("1.0.0");
    source(local = "src/dotfiles");

    bash {
        mkdir -p $NUX_PREFIX/share
        cp -r . $NUX_PREFIX/share/dotfiles
    }

    unsafe bash {
        ln -sfn $NUX_PREFIX/share/dotfiles/vimrc $HOME/.vimrc
    }
}
```

`unsafe bash` works exactly like `bash`: one command per line, `\` to
continue, the same variables, the same `${name}` replacement, logged in
`build.log`. The only difference is that its commands run **directly on
your machine, with your permissions**, and none of the sandbox's
protections.

### Consent

Because an unsafe command can do anything you can, Nux never runs one
without your explicit agreement. Before building, `nux sync` (and
`nux install`, `nux remove`) lists every unsafe command it is about to run:

```
warning: the following commands are marked `unsafe` and will run on your machine WITHOUT the sandbox's protections:
  dotfiles:
    $ ln -sfn $NUX_PREFIX/share/dotfiles/vimrc $HOME/.vimrc

Continue? [Y/n] y

Run these commands outside the sandbox? Type `yes` to agree: yes
```

- Only a typed **`yes`** agrees. Pressing Enter alone, or anything else,
  cancels the sync without changing anything.
- **`-y` does not answer this question.** A non-interactive sync with
  unsafe commands fails, before building anything:

  ```
  error: some packages request commands to run outside the sandbox; review them and pass `--allow-unsafe` to run them
  ```

  Pass `--allow-unsafe` too, once you have read the commands:
  `nux sync -y --allow-unsafe`.
- Only packages **about to be built** are asked about. Once a package is
  installed, later syncs that don't rebuild it don't ask again.

In `build.log`, unsafe commands are marked so you can tell them apart:

```
$ mkdir -p $NUX_PREFIX/share
$ (unsafe, not sandboxed) ln -sfn $NUX_PREFIX/share/dotfiles/vimrc $HOME/.vimrc
```

Marking a block `unsafe`, or removing the mark, counts as a change to the
recipe: the package is rebuilt.

### When to use it

Prefer `bash` whenever you can. Most "permission denied" or "read-only file
system" errors mean the build installs to a fixed path; pointing it at
`$NUX_PREFIX` fixes them without leaving the sandbox (see
[Troubleshooting](../../lessons/10-troubleshooting.md#read-only-file-system-during-a-build)).
Keep unsafe blocks small, put them after the regular build, and only use
them for what truly needs your machine. Read the unsafe commands of recipes
you didn't write before agreeing.

When the sandbox is off (`mode = "off"`, or unavailable with
`mode = "auto"`), every command already runs unsandboxed; unsafe commands
still need your agreement.

## Errors

| Message | Cause |
| --- | --- |
| `` `bash` block must come after a `version(...)` call `` | A `bash` block before the first `version`. |
| `unclosed bash block` | No `}` closes the block. |
| `` `if` has no closing `fi` `` (and `case`, `do`, `{`, `(`, `$(`) | A compound command is not closed. |
| `` `'` has no closing `'` `` (and `"`, `` ` ``) | A quote is not closed. |
| ``the here-document has no `EOF` line to end it`` | No line holds the delimiter. |
| `nothing follows this operator: the command is incomplete` | The block ends with `&&`, `\|\|` or `\|`. |
| ``expected `bash`, found ...`` | `unsafe` followed by something else. |
| `failed to build x 1.0: `...` exited with exit status: 1` | A command failed; the full log is in `build.log`. |

## See also

- [Lesson 4: How the `bash` block runs](../../lessons/04-your-first-recipe.md#how-the-bash-block-runs)
- [Lesson 9: Commands outside the sandbox](../../lessons/09-configuration-and-sandbox.md#commands-outside-the-sandbox-unsafe-bash)
- [Build environment variables](../build-environment.md)
