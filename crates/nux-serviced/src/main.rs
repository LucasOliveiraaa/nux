//! `nux-serviced`: the service manager daemon. `nux svc` starts it when
//! needed; it can also run on its own, for example from a login script or
//! a systemd user unit.

use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
nux-serviced - run and supervise Nux services

Usage:
    nux-serviced [--config-dir <path>] [--home <path>] [--socket <path>]

Runs in the foreground until stopped with `nux svc shutdown`, SIGTERM or
SIGINT; SIGHUP reloads service definitions. Control it with `nux svc`.

Options:
    --config-dir <path>   Nux's configuration directory; service files are
                          in its services/ [default: $NUX_CONFIG_DIR, or
                          $XDG_CONFIG_HOME/nux, or ~/.config/nux]
    --home <path>         The Nux workspace [default: $NUX_HOME, or ~/.nux]
    --socket <path>       Where to listen [default: $NUX_SERVICED_SOCKET, or
                          $XDG_RUNTIME_DIR/nux-serviced.sock]
    -V, --version         Print the version
    -h, --help            Print this help
";

fn main() -> ExitCode {
    let (mut config_dir, mut home, mut socket) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let slot = match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("nux-serviced {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--config-dir" => &mut config_dir,
            "--home" => &mut home,
            "--socket" => &mut socket,
            other => {
                eprintln!("nux-serviced: unexpected argument `{other}`; see `nux-serviced --help`");
                return ExitCode::from(2);
            }
        };
        let Some(value) = args.next() else {
            eprintln!("nux-serviced: `{arg}` expects a path");
            return ExitCode::from(2);
        };
        *slot = Some(PathBuf::from(value));
    }

    let defaults = nuxserviced::Paths::from_env();
    let paths = match (config_dir, home, defaults) {
        (Some(config_dir), Some(workspace), _) => nuxserviced::Paths {
            config_dir,
            workspace,
            socket: nux_serviced_proto::socket_path(),
        },
        (config_dir, workspace, Some(defaults)) => nuxserviced::Paths {
            config_dir: config_dir.unwrap_or(defaults.config_dir),
            workspace: workspace.unwrap_or(defaults.workspace),
            socket: defaults.socket,
        },
        _ => {
            eprintln!("nux-serviced: HOME is not set; pass `--config-dir` and `--home`");
            return ExitCode::from(2);
        }
    };
    let paths = nuxserviced::Paths {
        socket: socket.unwrap_or(paths.socket),
        ..paths
    };
    match nuxserviced::run(paths) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nux-serviced: {e}");
            ExitCode::FAILURE
        }
    }
}
