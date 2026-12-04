# Reference

One page per thing, to look up once you know your way around (the
[lessons](../introduction.md) teach it step by step).

**Using Nux**

- [Quick reference](quick-reference.md): everything on one page, with links.
- [Commands](commands.md): every `nux` command and option.
- [Environments: `Nux.toml`](environment-file.md): what an environment requests.
- [Configuration: `config.toml`](configuration.md): settings for every environment.
- [Version requirements](version-requirements.md): `latest`, `^1.2`, `>=2, <3`...
- [Workspace layout](workspace-layout.md): what Nux keeps where.

**Writing recipes**

- [The recipe language](language.md): values, variables, conditions and loops.
- [Recipe functions](functions/README.md): `version`, `source`,
  `add_dependency`, `bash`, `set_bin`... one page each.
- [Build-system helpers](build-systems/README.md): `autotools`, `cmake`,
  `meson`, `make`, `cargo` and `go`.
- [Build environment variables](build-environment.md): what build commands see.

**Running services**

- [Services](services.md): service files, `nux svc`, logs and the daemon.
