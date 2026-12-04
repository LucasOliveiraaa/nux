# Lesson 4: Your first recipe

So far you have used recipes others wrote. Now you write one. You will
package a small C program that lives next to its recipe, so there is
nothing to download.

## Set up

Create an environment with its own recipe repository, and a folder in it
for the recipe and its files:

```sh
mkdir -p tools/repository/greet/src
cd tools
```

```toml
# Nux.toml
[environment]
name = "tools"

[packages]
greet = "latest"

[[repository]]
path = "./repository"
```

And the program, in `repository/greet/src/greet.c`:

```c
#include <stdio.h>

int main(int argc, char **argv) {
    printf("Hello, %s!\n", argc > 1 ? argv[1] : "world");
    return 0;
}
```

## Write the recipe

Create the recipe next to it, `repository/greet/greet.nux`:

```nux
program greet {
    version("1.0.0");
    source(local = "src");

    bash {
        mkdir -p $NUX_PREFIX/bin
        cc greet.c -o $NUX_PREFIX/bin/greet
    }

    set_bin("bin/greet");
}
```

Line by line:

- **`program greet { ... }`** names the package. That is the name you use in
  `[packages]` and `nux install`. Names are letters, digits and `_`.
- **`version("1.0.0")`** declares a version. Everything after it describes
  that version.
- **`source(local = "src")`** says where the source is: here, the `src`
  folder next to the recipe. Local sources must be inside the recipe's
  folder, so a recipe can't reach files elsewhere on your machine.
- **`bash { ... }`** holds the build commands. Nux runs them in a copy of the
  source, so `greet.c` is right there.

Nux finds recipes anywhere in the repository folder, subfolders included,
so each recipe can keep its files in a folder of its own like this:

```text
tools/
├── Nux.toml
└── repository/
    └── greet/
        ├── greet.nux
        └── src/
            └── greet.c
```
- **`$NUX_PREFIX`** is where the package must install its files. Each version
  of each package has its own.
- **`set_bin("bin/greet")`** tells Nux which file is the program, relative to
  `$NUX_PREFIX`. Nux links it as `~/.nux/bin/greet`.

## Build and run it

```sh
nux sync
```

```
The following packages will be built:
  greet 1.0.0
...
  Building greet... Done!
...
Nux finished syncing the environment.
```

```sh
greet
greet Nux
```

```
Hello, world!
Hello, Nux!
```

## How the `bash` block runs

A few rules worth knowing before you write longer builds:

- **One command at a time.** Each command runs in its own shell, so `cd` or
  `export` in one has no effect on the next. Chain them instead:
  `cd src && make`.
- **A command can span lines**: after a trailing `\`, `&&`, `||` or `|`,
  inside quotes, in an `if ... fi` or a `for ... done`, and with a
  here-document (`cat << EOF` ... `EOF`). Nux reads the block like the
  shell does to tell where each command ends.
- **The first failing command stops the build.**
- **Nux variables** written `${name}` are replaced by their value (more in
  lesson 5). Anything else, like `$NUX_PREFIX` or `$HOME`, is left for the
  shell.
- **Comments** start with `//` outside `bash` blocks, and `#` inside them.
- **Commands run in a sandbox**: they can write the build directory and
  `$NUX_PREFIX`, and little else. Lesson 9 explains why, and `unsafe bash`,
  for the rare command that must reach outside.

The [`bash` reference](../reference/functions/bash.md) has every detail.

## When a build fails

Break the build on purpose, by linking a library that doesn't exist:

```nux
cc greet.c -lnothere -o $NUX_PREFIX/bin/greet
```

Recipes are read every time Nux runs, so after saving the file, `nux sync`
notices the change and rebuilds:

```
  Building greet... Failed

error: failed to build greet 1.0.0: `cc greet.c -lnothere -o $NUX_PREFIX/bin/greet` exited with exit status: 1
$ mkdir -p $NUX_PREFIX/bin
$ cc greet.c -lnothere -o $NUX_PREFIX/bin/greet
/usr/bin/ld: cannot find -lnothere: No such file or directory
collect2: error: ld returned 1 exit status
full log: /home/you/.nux/packages/greet/1.0.0/build.log
```

Nux shows the command that failed and the end of its output. The full log
has everything the build printed. Fix the recipe and run `nux sync` again:
Nux retries only what failed.

While a package is broken like this, its command doesn't work either. Fix the
recipe, sync again, and it is back.

## When the recipe itself is wrong

Mistakes in the recipe are caught before anything is built, and point at the
exact place:

```nux
version(1.0);
```

```
error: argument `version` of `version` must be a string, found number
 --> ./repository/greet.nux:2:13
  |
2 |     version(1.0);
  |             ^^^
```

## When Nux rebuilds

Nux rebuilds a package when its recipe changes in a way that matters: its
commands, source, version, dependencies or `set_bin`. `//` comments and
blank lines don't count. A `#` line inside a `bash` block is part of the
build, so changing it does trigger a rebuild.

Nux does **not** watch the files of a `local` source. After editing
`greet.c`, bump the version so Nux builds again:

```nux
version("1.0.1");
```

The finished environment is in `example/hello`, if you want to compare.

## A command that is a script

Sometimes a package's command is just a small shell script: a wrapper that
runs another program with the right options. There is nothing to build, so
the recipe can hand the script to `set_bin` directly. Add a recipe in a
folder of its own, `repository/hi/hi.nux`:

```nux
program hi {
    version("1.0.0");
    add_dependency(greet);
    set_bin(script = read_file("hi.sh"), name = "hi");
}
```

and the script next to it, `repository/hi/hi.sh`:

```sh
exec greet "${1:-Nux}"
```

- **`read_file("hi.sh")`** returns the contents of a file in the recipe's
  folder. Like local sources, it can't read anything outside that folder.
- **`set_bin(script = ..., name = "hi")`** makes Nux write the script as the
  package's command, `~/.nux/bin/hi`. In the script, `$NUX_PREFIX` is the
  package's install directory, as in build commands.

Request `hi = "latest"` in `Nux.toml`, sync, and run it:

```sh
hi
hi you
```

```
Hello, Nux!
Hello, you!
```

For a short script, a `"""` text block keeps it in the recipe itself:

```nux
set_bin(name = "hi", script = """
    exec greet "${1:-Nux}"
    """);
```

A text block spans lines, loses the indentation its lines share, and leaves
`${...}` that aren't recipe variables to the shell. Changing the script, in
either form, counts as a change to the recipe, so Nux reinstalls it.

### Keep the real program out of your commands

A wrapper usually runs a program the recipe builds, and that program
shouldn't be a command of its own. [`private_artifact`](../reference/functions/private_artifact.md)
keeps it, with its files, apart from your commands. Add
`repository/greeter/greeter.nux`:

```nux
program greeter {
    version("1.0.0");
    bash {
        mkdir -p app
        echo "Hello from the app's own files" > app/message.txt
        cat << 'EOF' > app/run
        #!/bin/sh
        cat "$(dirname "$0")/message.txt"
        EOF
        chmod +x app/run
    }
    let app = private_artifact("app");
    set_bin(name = "greeter", script = """
        exec "${app}/run"
        """);
}
```

The commands build `app/` in the build directory, which is deleted after
the build. `private_artifact("app")` tells Nux to move it into the package's
install directory first, and returns where it will be. The script uses
that path. Request `greeter = "latest"`, sync, and run it:

```sh
greeter
```

```
Hello from the app's own files
```

`~/.nux/bin` gained `greeter`, and nothing else: `run` isn't a command.

## What you learned

- A recipe is a **`program`** with one or more **`version`**s.
- **`source(local = ...)`** builds from files in the recipe's folder.
- **`bash { ... }`** runs build commands. Install into **`$NUX_PREFIX`**.
- **`set_bin`** says which file is the program, so Nux links it.
- Failed builds show the failing command and point at **`build.log`**.
- Changing the recipe triggers a rebuild. To rebuild after editing a
  `local` source, **bump the version**.
- A recipe can live in **a folder of its own**, with its source and files.
- **`read_file`** reads a file next to the recipe; **`set_bin(script = ...)`**
  installs a script as the package's command.
- **`private_artifact`** keeps a program the script runs, without making it
  a command.

Next: [Packaging real software](05-packaging-real-software.md), with
downloads and build systems.
