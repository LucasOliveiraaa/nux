//! Service definitions, from two places:
//!
//! - service files: `<config>/services/<name>.toml`, written by hand;
//! - environment records: `<workspace>/state/environments/*.json`, where
//!   `nux sync` records the `service(...)` declarations of the packages an
//!   environment uses.
//!
//! A service file overrides a recipe's service of the same name, so a
//! user can change how a packaged service runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nux_serviced_proto::{Origin, RestartPolicy};
use serde::Deserialize;

/// Where the daemon finds definitions and keeps its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// Nux's configuration directory (`~/.config/nux`).
    pub config_dir: PathBuf,
    /// The Nux workspace (`~/.nux`).
    pub workspace: PathBuf,
    pub socket: PathBuf,
}

impl Paths {
    /// Defaults from the environment: `$NUX_CONFIG_DIR`, otherwise
    /// `$XDG_CONFIG_HOME/nux`, otherwise `~/.config/nux`; `$NUX_HOME`,
    /// otherwise `~/.nux`. `None` without even `$HOME`.
    pub fn from_env() -> Option<Self> {
        let var = |name| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let home = var("HOME");
        let config_dir = var("NUX_CONFIG_DIR")
            .or_else(|| var("XDG_CONFIG_HOME").map(|d| d.join("nux")))
            .or_else(|| home.as_ref().map(|h| h.join(".config").join("nux")))?;
        let workspace = var("NUX_HOME").or_else(|| home.map(|h| h.join(".nux")))?;
        Some(Self {
            config_dir,
            workspace,
            socket: nux_serviced_proto::socket_path(),
        })
    }

    /// Hand-written service files.
    pub fn services_dir(&self) -> PathBuf {
        self.config_dir.join("services")
    }

    /// One log file per service, and the daemon's own.
    pub fn logs_dir(&self) -> PathBuf {
        self.workspace.join("services").join("logs")
    }

    pub fn log_file(&self, service: &str) -> PathBuf {
        self.logs_dir().join(format!("{service}.log"))
    }

    fn records_dir(&self) -> PathBuf {
        self.workspace.join("state").join("environments")
    }
}

/// What a service file says. Every field but `exec` is optional.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSpec {
    #[serde(default)]
    pub description: Option<String>,
    /// A shell command (run with `sh -c`), or a program and its arguments.
    pub exec: Exec,
    /// The working directory; `~` is the home directory. Relative paths
    /// are relative to the home directory. [default: the home directory]
    #[serde(default)]
    pub dir: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub restart: RestartPolicy,
    /// Seconds before restarting.
    #[serde(default = "defaults::restart_delay")]
    pub restart_delay: f64,
    /// Restarts in a row before giving up; 0 never gives up. A run of at
    /// least [`STABLE_RUN`] starts the count again.
    #[serde(default = "defaults::max_restarts")]
    pub max_restarts: u32,
    /// Seconds to wait after SIGTERM before SIGKILL.
    #[serde(default = "defaults::stop_timeout")]
    pub stop_timeout: f64,
    /// Seconds to wait after starting before starting services that
    /// require this one; it must still be running then.
    #[serde(default)]
    pub ready_delay: f64,
}

mod defaults {
    pub fn restart_delay() -> f64 {
        1.0
    }
    pub fn max_restarts() -> u32 {
        5
    }
    pub fn stop_timeout() -> f64 {
        10.0
    }
}

/// How long a process must run for its restarts to count from zero again.
pub const STABLE_RUN: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Exec {
    Shell(String),
    Args(Vec<String>),
}

/// A service ready to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub name: String,
    pub origin: Origin,
    pub description: Option<String>,
    pub program: String,
    pub args: Vec<String>,
    pub dir: PathBuf,
    pub env: Vec<(String, String)>,
    pub requires: Vec<String>,
    pub after: Vec<String>,
    pub autostart: bool,
    pub restart: RestartPolicy,
    pub restart_delay: Duration,
    pub max_restarts: u32,
    pub stop_timeout: Duration,
    pub ready_delay: Duration,
}

impl Definition {
    /// Checks `spec` and resolves it for `name`; `home` resolves `dir`.
    pub fn new(
        name: &str,
        origin: Origin,
        spec: ServiceSpec,
        home: Option<&Path>,
    ) -> Result<Self, String> {
        check_name(name)?;
        let (program, args) = match spec.exec {
            Exec::Shell(command) if command.trim().is_empty() => {
                return Err("`exec` is empty".into());
            }
            Exec::Shell(command) => ("sh".to_string(), vec!["-c".to_string(), command]),
            Exec::Args(mut args) if !args.is_empty() && !args[0].is_empty() => {
                let program = args.remove(0);
                (program, args)
            }
            Exec::Args(_) => return Err("`exec` needs a program".into()),
        };
        for other in spec.requires.iter().chain(&spec.after) {
            check_name(other).map_err(|e| format!("in `requires` or `after`: {e}"))?;
            if other == name {
                return Err("a service cannot depend on itself".into());
            }
        }
        let seconds = |field: &str, value: f64| {
            if (0.0..1e9).contains(&value) {
                Ok(Duration::from_secs_f64(value))
            } else {
                Err(format!(
                    "`{field}` must be a number of seconds, found {value}"
                ))
            }
        };
        let dir = match (spec.dir.as_deref(), home) {
            (Some("~"), Some(home)) => home.to_path_buf(),
            (Some(dir), Some(home)) if dir.starts_with("~/") => home.join(&dir[2..]),
            (Some(dir), _) if Path::new(dir).is_absolute() => PathBuf::from(dir),
            (Some(dir), Some(home)) => home.join(dir),
            (None, Some(home)) => home.to_path_buf(),
            (_, None) => PathBuf::from("/"),
        };
        Ok(Self {
            name: name.to_string(),
            origin,
            description: spec.description.filter(|d| !d.is_empty()),
            program,
            args,
            dir,
            env: spec.env.into_iter().collect(),
            requires: spec.requires,
            after: spec.after,
            autostart: spec.autostart,
            restart: spec.restart,
            restart_delay: seconds("restart_delay", spec.restart_delay)?,
            max_restarts: spec.max_restarts,
            stop_timeout: seconds("stop_timeout", spec.stop_timeout)?,
            ready_delay: seconds("ready_delay", spec.ready_delay)?,
        })
    }

    /// The command line, for display.
    pub fn command(&self) -> String {
        std::iter::once(&self.program)
            .chain(&self.args)
            .map(|arg| quote(arg))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `arg`, quoted for a shell when needed.
fn quote(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c));
    if plain {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

/// Service names: letters, digits, `-`, `_`, `.` and `@`, not starting
/// with `.` or `-`. They name log files, so nothing else is allowed.
pub fn check_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 128
        && !name.starts_with(['.', '-'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "invalid service name `{name}`: use letters, digits, `-`, `_`, `.` and `@`, not starting with `.` or `-`"
        ))
    }
}

/// Every definition that could be loaded, and why the others could not.
#[derive(Debug, Default)]
pub struct Loaded {
    pub services: BTreeMap<String, Definition>,
    pub errors: Vec<String>,
}

/// Reads every definition: from environment records, then from service
/// files, which override them.
pub fn load(paths: &Paths) -> Loaded {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut loaded = Loaded::default();
    load_records(&paths.records_dir(), home.as_deref(), &mut loaded);
    load_files(&paths.services_dir(), home.as_deref(), &mut loaded);
    loaded
}

/// The files in `dir` with extension `ext`, sorted; none if `dir` is missing.
fn files(dir: &Path, ext: &str, errors: &mut Vec<String>) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            errors.push(format!("cannot read `{}`: {e}", dir.display()));
            return Vec::new();
        }
    };
    let mut files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == ext) && p.is_file())
        .collect();
    files.sort();
    files
}

fn load_files(dir: &Path, home: Option<&Path>, loaded: &mut Loaded) {
    for file in files(dir, "toml", &mut loaded.errors) {
        let name = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let result = std::fs::read_to_string(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| toml::from_str::<ServiceSpec>(&text).map_err(|e| e.to_string()))
            .and_then(|spec| {
                let origin = Origin::File { path: file.clone() };
                Definition::new(&name, origin, spec, home)
            });
        match result {
            Ok(definition) => {
                loaded.services.insert(name, definition);
            }
            Err(e) => loaded
                .errors
                .push(format!("`{}`: {}", file.display(), e.trim_end())),
        }
    }
}

fn load_records(dir: &Path, home: Option<&Path>, loaded: &mut Loaded) {
    for file in files(dir, "json", &mut loaded.errors) {
        let invalid = |e: &dyn std::fmt::Display| format!("`{}`: {e}", file.display());
        let record: serde_json::Value = match std::fs::read_to_string(&file)
            .map_err(|e| invalid(&e))
            .and_then(|text| serde_json::from_str(&text).map_err(|e| invalid(&e)))
        {
            Ok(record) => record,
            Err(e) => {
                loaded.errors.push(e);
                continue;
            }
        };
        let environment = record
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or_default()
            .to_string();
        let Some(services) = record.get("services").and_then(|s| s.as_array()) else {
            continue;
        };
        for service in services {
            match record_service(service, &environment, home) {
                Ok(definition) => match loaded.services.get(&definition.name) {
                    // Environments sharing a package version share its services.
                    Some(existing) if same_package(existing, &definition) => {}
                    Some(existing) => loaded.errors.push(format!(
                        "service `{}` is declared by {} and by {}; using the first",
                        definition.name,
                        describe(&existing.origin),
                        describe(&definition.origin)
                    )),
                    None => {
                        loaded.services.insert(definition.name.clone(), definition);
                    }
                },
                Err(e) => loaded.errors.push(invalid(&e)),
            }
        }
    }
}

/// A service of an environment record: the shape of a service file, plus
/// its name and the package declaring it.
fn record_service(
    service: &serde_json::Value,
    environment: &str,
    home: Option<&Path>,
) -> Result<Definition, String> {
    let mut fields = service
        .as_object()
        .cloned()
        .ok_or("a service is not an object")?;
    let mut take = |key: &str| match fields.remove(key) {
        Some(serde_json::Value::String(s)) => Ok(s),
        _ => Err(format!("a service has no `{key}`")),
    };
    let (name, package, version) = (take("name")?, take("package")?, take("version")?);
    let spec: ServiceSpec = serde_json::from_value(serde_json::Value::Object(fields))
        .map_err(|e| format!("service `{name}`: {e}"))?;
    let origin = Origin::Package {
        package,
        version,
        environment: environment.to_string(),
    };
    Definition::new(&name, origin, spec, home).map_err(|e| format!("service `{name}`: {e}"))
}

fn same_package(a: &Definition, b: &Definition) -> bool {
    let key = |d: &Definition| match &d.origin {
        Origin::Package {
            package, version, ..
        } => Some((package.clone(), version.clone())),
        Origin::File { .. } => None,
    };
    key(a).is_some() && key(a) == key(b) && {
        let mut b = b.clone();
        b.origin = a.origin.clone();
        *a == b
    }
}

/// `package 1.0 (environment dev)` or `/path/to/file.toml`.
pub fn describe(origin: &Origin) -> String {
    match origin {
        Origin::File { path } => path.display().to_string(),
        Origin::Package {
            package,
            version,
            environment,
        } => format!("{package} {version} (environment {environment})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("nux-serviced-config-{}", std::process::id()))
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn paths(dir: &Path) -> Paths {
        Paths {
            config_dir: dir.join("config"),
            workspace: dir.join("workspace"),
            socket: dir.join("sock"),
        }
    }

    #[test]
    fn service_files_with_defaults() {
        let dir = temp("files");
        let paths = paths(&dir);
        std::fs::create_dir_all(paths.services_dir()).unwrap();
        std::fs::write(
            paths.services_dir().join("web.toml"),
            r#"
description = "The site"
exec = ["/usr/bin/python3", "-m", "http.server", "8000"]
dir = "/srv"
env = { PYTHONUNBUFFERED = "1" }
requires = ["db"]
autostart = true
restart = "always"
"#,
        )
        .unwrap();
        std::fs::write(
            paths.services_dir().join("db.toml"),
            "exec = \"redis-server --port 0\"",
        )
        .unwrap();
        std::fs::write(
            paths.services_dir().join("bad.toml"),
            "exec = \"x\"\ntypo = 1",
        )
        .unwrap();
        std::fs::write(paths.services_dir().join("-x.toml"), "exec = \"x\"").unwrap();
        std::fs::write(paths.services_dir().join("notes.txt"), "ignored").unwrap();

        let loaded = load(&paths);
        assert_eq!(loaded.services.keys().collect::<Vec<_>>(), ["db", "web"]);
        let web = &loaded.services["web"];
        assert_eq!(web.program, "/usr/bin/python3");
        assert_eq!(web.args, ["-m", "http.server", "8000"]);
        assert_eq!(web.dir, Path::new("/srv"));
        assert_eq!(web.env, [("PYTHONUNBUFFERED".into(), "1".into())]);
        assert_eq!(web.requires, ["db"]);
        assert!(web.autostart);
        assert_eq!(web.restart, RestartPolicy::Always);
        let db = &loaded.services["db"];
        assert_eq!(
            (db.program.as_str(), db.args.clone()),
            ("sh", vec!["-c".into(), "redis-server --port 0".into()])
        );
        assert_eq!(db.restart, RestartPolicy::OnFailure);
        assert_eq!(db.stop_timeout, Duration::from_secs(10));
        assert_eq!(db.command(), "sh -c 'redis-server --port 0'");

        assert_eq!(loaded.errors.len(), 2, "{:?}", loaded.errors);
        assert!(
            loaded.errors[0].contains("-x.toml")
                && loaded.errors[0].contains("invalid service name")
        );
        assert!(
            loaded.errors[1].contains("bad.toml")
                && loaded.errors[1].contains("unknown field `typo`")
        );
    }

    #[test]
    fn records_declare_services_that_files_override() {
        let dir = temp("records");
        let paths = paths(&dir);
        std::fs::create_dir_all(paths.records_dir()).unwrap();
        let record = |env: &str, version: &str, exec: &str| {
            format!(
                r#"{{"name": "{env}", "path": "/x/Nux.toml", "packages": [],
                    "services": [{{"name": "redis", "package": "redis", "version": "{version}",
                                   "description": null, "exec": "{exec}", "dir": "/p",
                                   "env": {{"NUX_PREFIX": "/p"}}, "requires": [], "after": [],
                                   "autostart": false, "restart": "on-failure"}}]}}"#
            )
        };
        std::fs::write(
            paths.records_dir().join("a.json"),
            record("a", "7", "redis-server"),
        )
        .unwrap();
        std::fs::write(
            paths.records_dir().join("b.json"),
            record("b", "7", "redis-server"),
        )
        .unwrap();
        std::fs::write(
            paths.records_dir().join("c.json"),
            record("c", "8", "redis-server8"),
        )
        .unwrap();

        let loaded = load(&paths);
        let redis = &loaded.services["redis"];
        assert_eq!(
            redis.origin,
            Origin::Package {
                package: "redis".into(),
                version: "7".into(),
                environment: "a".into()
            }
        );
        assert_eq!(redis.dir, Path::new("/p"));
        assert_eq!(redis.env, [("NUX_PREFIX".into(), "/p".into())]);
        // Same version in `b`: shared. Another in `c`: a conflict.
        assert_eq!(
            loaded.errors,
            [
                "service `redis` is declared by redis 7 (environment a) and by redis 8 (environment c); using the first"
            ]
        );

        std::fs::create_dir_all(paths.services_dir()).unwrap();
        std::fs::write(
            paths.services_dir().join("redis.toml"),
            "exec = \"my-redis\"",
        )
        .unwrap();
        let loaded = load(&paths);
        assert!(matches!(
            loaded.services["redis"].origin,
            Origin::File { .. }
        ));
    }

    #[test]
    fn invalid_definitions() {
        let spec = |text: &str| toml::from_str::<ServiceSpec>(text).unwrap();
        let new = |text: &str| {
            Definition::new(
                "s",
                Origin::File {
                    path: "/s.toml".into(),
                },
                spec(text),
                None,
            )
        };
        assert_eq!(new("exec = \"  \"").unwrap_err(), "`exec` is empty");
        assert_eq!(new("exec = []").unwrap_err(), "`exec` needs a program");
        assert_eq!(
            new("exec = \"x\"\nrequires = [\"s\"]").unwrap_err(),
            "a service cannot depend on itself"
        );
        assert_eq!(
            new("exec = \"x\"\nstop_timeout = -1").unwrap_err(),
            "`stop_timeout` must be a number of seconds, found -1"
        );
        assert!(toml::from_str::<ServiceSpec>("exec = \"x\"\nrestart = \"sometimes\"").is_err());
    }
}
