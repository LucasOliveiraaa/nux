# Version requirements

Used in `Nux.toml`'s `[packages]`, in `nux install name@requirement`, and in
[`add_dependency`](functions/add_dependency.md).

| Requirement | Matches |
| --- | --- |
| `latest` or `*` | Any version. |
| `1.2.3` or `=1.2.3` | Exactly 1.2.3 (`1.2` equals `1.2.0`). |
| `^1.2.3` | The same leftmost non-zero part, at least 1.2.3: `>=1.2.3, <2`. For `^0.2.3`: `>=0.2.3, <0.3`. |
| `~1.2.3` | The same minor version, at least 1.2.3: `>=1.2.3, <1.3`. |
| `>1`, `>=1.2`, `<2`, `<=3` | Comparisons. |
| `>=1.2, <2` | Every part at once, separated by commas. |

## Which version is chosen

When several declared versions match every requirement on a package:

1. the version recorded in `Nux.lock`, if it still matches;
2. otherwise, a version the host provides (see [`use_host`](functions/use_host.md));
3. otherwise, the newest.

## Comparing versions

Versions are compared part by part (split on `.`, `-` and `+`): numbers as
numbers (`1.10` > `1.9`), missing parts as `0` (`1.2` = `1.2.0`), and text
before numbers (`1.0.rc1` < `1.0.0`). See [`version`](functions/version.md).
