use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::Duration,
};

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use serde::Serialize;
use x3d_core::{Error, Status, SysfsController, X3dMode};

const JSON_SCHEMA_VERSION: u8 = 1;

#[derive(Parser)]
#[command(about = "Inspect and set the AMD X3D scheduler preference", version)]
struct Cli {
    /// Select human-readable text or a stable JSON response.
    #[arg(long, global = true, value_enum, default_value = "text")]
    format: OutputFormat,

    /// Shorthand for --format json.
    #[arg(long, global = true, conflicts_with = "format")]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// Print the current kernel-reported mode.
    Status,
    /// Print a complete read-only X3D and CPU scheduling snapshot.
    Info,
    /// Set the mode and verify the kernel-reported result.
    Set { mode: Mode },
    /// Check whether this system is ready to use x3dctl.
    Doctor,
    /// Print the mode when it changes. Stop with Ctrl-C.
    Watch {
        /// Polling interval in seconds.
        #[arg(long, default_value = "2", value_parser = positive_interval)]
        interval: Duration,
    },
    /// Explain what the scheduler preference does and does not do.
    Explain,
    /// Generate a shell-completion script.
    Completions { shell: Shell },
    /// Print configuration snippets without changing the system.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Print module and kernel-command-line options for a boot-time default.
    Print { mode: Mode },
}

#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Cache,
    Frequency,
}

impl From<Mode> for X3dMode {
    fn from(value: Mode) -> Self {
        match value {
            Mode::Cache => Self::Cache,
            Mode::Frequency => Self::Frequency,
        }
    }
}

#[derive(Serialize)]
struct ErrorResponse {
    schema_version: u8,
    ok: bool,
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct StatusResponse {
    schema_version: u8,
    command: &'static str,
    supported: bool,
    mode: &'static str,
    attribute_path: String,
}

#[derive(Serialize)]
struct SetResponse {
    schema_version: u8,
    command: &'static str,
    requested_mode: &'static str,
    mode: &'static str,
    attribute_path: String,
}

#[derive(Serialize)]
struct DoctorResponse {
    schema_version: u8,
    command: &'static str,
    kernel_release: Option<String>,
    driver_kind: &'static str,
    supported: bool,
    mode: Option<&'static str>,
    attribute_path: Option<String>,
    write_access: Option<bool>,
    issue: Option<ErrorDetail>,
}

#[derive(Serialize)]
struct WatchResponse {
    schema_version: u8,
    command: &'static str,
    event: &'static str,
    mode: &'static str,
}

#[derive(Serialize)]
struct ExplainResponse {
    schema_version: u8,
    command: &'static str,
    cache_mode: &'static str,
    frequency_mode: &'static str,
    does_not_change: &'static [&'static str],
}

#[derive(Serialize)]
struct ConfigResponse {
    schema_version: u8,
    command: &'static str,
    mode: &'static str,
    module_option: String,
    kernel_parameter: String,
}

#[derive(Serialize)]
struct InfoResponse {
    schema_version: u8,
    command: &'static str,
    system: SystemInfo,
    cpu: CpuInfo,
    x3d: X3dInfo,
    topology: Vec<CpuTopology>,
    l3_caches: Vec<L3Cache>,
    amd_pstate: Option<AmdPstateInfo>,
}

#[derive(Serialize)]
struct SystemInfo {
    kernel_release: Option<String>,
    architecture: &'static str,
}

#[derive(Serialize)]
struct CpuInfo {
    vendor_id: Option<String>,
    model_name: Option<String>,
    online_cpus: Option<String>,
    discovered_cpu_count: usize,
}

#[derive(Serialize)]
struct X3dInfo {
    supported: bool,
    driver_kind: &'static str,
    mode: Option<&'static str>,
    attribute_path: Option<String>,
    write_access: Option<bool>,
    issue: Option<ErrorDetail>,
}

#[derive(Serialize)]
struct CpuTopology {
    cpu: u32,
    package_id: Option<String>,
    die_id: Option<String>,
    core_id: Option<String>,
    thread_siblings: Option<String>,
}

#[derive(Serialize)]
struct L3Cache {
    size: Option<String>,
    shared_cpus: String,
}

#[derive(Serialize)]
struct AmdPstateInfo {
    status: Option<String>,
    prefcore: Option<String>,
    dynamic_epp: Option<String>,
    policies: Vec<CpuPolicy>,
}

#[derive(Serialize)]
struct CpuPolicy {
    policy: u32,
    cpus: Option<String>,
    driver: Option<String>,
    governor: Option<String>,
    energy_performance_preference: Option<String>,
    current_frequency_khz: Option<String>,
    minimum_frequency_khz: Option<String>,
    maximum_frequency_khz: Option<String>,
    preferred_core_enabled: Option<String>,
    preferred_core_ranking: Option<String>,
}

#[derive(Clone)]
struct SystemPaths {
    sys: PathBuf,
    proc: PathBuf,
}

impl SystemPaths {
    fn host() -> Self {
        Self {
            sys: PathBuf::from("/sys"),
            proc: PathBuf::from("/proc"),
        }
    }

    fn sys(&self, path: impl AsRef<Path>) -> PathBuf {
        self.sys.join(path)
    }

    fn proc(&self, path: impl AsRef<Path>) -> PathBuf {
        self.proc.join(path)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let format = if cli.json {
        OutputFormat::Json
    } else {
        cli.format
    };
    let controller = SysfsController::new();
    let paths = SystemPaths::host();

    match cli.command {
        Command::Status => run_status(format, &controller),
        Command::Info => run_info(format, &controller, &paths),
        Command::Set { mode } => run_set(format, &controller, mode.into()),
        Command::Doctor => run_doctor(format, &controller, &paths),
        Command::Watch { interval } => run_watch(format, &controller, interval),
        Command::Explain => run_explain(format),
        Command::Completions { shell } => run_completions(shell),
        Command::Config {
            command: ConfigCommand::Print { mode },
        } => run_config_print(format, mode.into()),
    }
}

fn run_status(format: OutputFormat, controller: &SysfsController) -> ExitCode {
    match controller.status() {
        Ok(status) => {
            print_status(format, "status", &status);
            ExitCode::SUCCESS
        }
        Err(error) => print_error(format, &error),
    }
}

fn run_info(format: OutputFormat, controller: &SysfsController, paths: &SystemPaths) -> ExitCode {
    let response = collect_info(controller, paths);

    match format {
        OutputFormat::Text => print_info_text(&response),
        OutputFormat::Json => print_json(&response),
    }
    ExitCode::SUCCESS
}

fn collect_info(controller: &SysfsController, paths: &SystemPaths) -> InfoResponse {
    let topology = collect_topology(paths);
    InfoResponse {
        schema_version: JSON_SCHEMA_VERSION,
        command: "info",
        system: SystemInfo {
            kernel_release: read_trimmed(paths.proc("sys/kernel/osrelease")),
            architecture: std::env::consts::ARCH,
        },
        cpu: CpuInfo {
            vendor_id: cpuinfo_value(paths, "vendor_id"),
            model_name: cpuinfo_value(paths, "model name"),
            online_cpus: read_trimmed(paths.sys("devices/system/cpu/online")),
            discovered_cpu_count: topology.len(),
        },
        x3d: collect_x3d_info(controller, paths),
        l3_caches: collect_l3_caches(paths, &topology),
        topology,
        amd_pstate: collect_amd_pstate_info(paths),
    }
}

fn run_set(format: OutputFormat, controller: &SysfsController, requested: X3dMode) -> ExitCode {
    match controller.set_mode(requested) {
        Ok(status) => {
            match format {
                OutputFormat::Text => println!("mode: {}", status.mode),
                OutputFormat::Json => print_json(&SetResponse {
                    schema_version: JSON_SCHEMA_VERSION,
                    command: "set",
                    requested_mode: requested.as_str(),
                    mode: status.mode.as_str(),
                    attribute_path: status.attribute_path.display().to_string(),
                }),
            }
            ExitCode::SUCCESS
        }
        Err(error) => print_error(format, &error),
    }
}

fn run_doctor(format: OutputFormat, controller: &SysfsController, paths: &SystemPaths) -> ExitCode {
    let kernel_release = read_trimmed(paths.proc("sys/kernel/osrelease"));
    let driver_module_loaded = paths.sys("module/amd_3d_vcache").exists();

    match controller.status() {
        Ok(status) => {
            let write_access = controller.check_write_access().is_ok();
            let driver_kind = if driver_module_loaded {
                "module"
            } else {
                "built_in"
            };
            match format {
                OutputFormat::Text => {
                    println!("supported: yes");
                    println!("mode: {}", status.mode);
                    println!("write access: {}", yes_no(write_access));
                    println!("kernel: {}", kernel_release.as_deref().unwrap_or("unknown"));
                    println!("driver: {driver_kind}");
                    if !write_access {
                        println!("hint: run `sudo x3dctl set <mode>` to change the mode.");
                    }
                }
                OutputFormat::Json => print_json(&DoctorResponse {
                    schema_version: JSON_SCHEMA_VERSION,
                    command: "doctor",
                    kernel_release,
                    driver_kind,
                    supported: true,
                    mode: Some(status.mode.as_str()),
                    attribute_path: Some(status.attribute_path.display().to_string()),
                    write_access: Some(write_access),
                    issue: None,
                }),
            }
            if write_access {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            let issue = error_detail(&error);
            let driver_kind = if driver_module_loaded {
                "module"
            } else {
                "not_detected"
            };
            match format {
                OutputFormat::Text => {
                    println!("supported: no");
                    println!("kernel: {}", kernel_release.as_deref().unwrap_or("unknown"));
                    println!("driver: {driver_kind}");
                    println!("issue: {}", issue.message);
                }
                OutputFormat::Json => print_json(&DoctorResponse {
                    schema_version: JSON_SCHEMA_VERSION,
                    command: "doctor",
                    kernel_release,
                    driver_kind,
                    supported: false,
                    mode: None,
                    attribute_path: None,
                    write_access: None,
                    issue: Some(issue),
                }),
            }
            ExitCode::FAILURE
        }
    }
}

fn run_watch(format: OutputFormat, controller: &SysfsController, interval: Duration) -> ExitCode {
    let mut previous = match controller.status() {
        Ok(status) => status.mode,
        Err(error) => return print_error(format, &error),
    };
    print_watch_event(format, "initial", previous);

    loop {
        thread::sleep(interval);
        let status = match controller.status() {
            Ok(status) => status,
            Err(error) => return print_error(format, &error),
        };
        if status.mode != previous {
            previous = status.mode;
            print_watch_event(format, "mode_changed", previous);
        }
    }
}

fn run_explain(format: OutputFormat) -> ExitCode {
    match format {
        OutputFormat::Text => {
            println!("cache: prioritizes cores in the CCD with the larger L3 cache.");
            println!("frequency: prioritizes cores in the CCD with the higher clock potential.");
            println!(
                "This changes scheduler rankings only; it does not pin processes or tune clocks."
            );
        }
        OutputFormat::Json => print_json(&ExplainResponse {
            schema_version: JSON_SCHEMA_VERSION,
            command: "explain",
            cache_mode: "Prioritizes cores in the CCD with the larger L3 cache.",
            frequency_mode: "Prioritizes cores in the CCD with the higher clock potential.",
            does_not_change: &["CPU affinity", "CPU frequency", "voltage", "power limits"],
        }),
    }
    ExitCode::SUCCESS
}

fn run_completions(shell: Shell) -> ExitCode {
    let mut command = Cli::command();
    generate(shell, &mut command, "x3dctl", &mut std::io::stdout());
    ExitCode::SUCCESS
}

fn run_config_print(format: OutputFormat, mode: X3dMode) -> ExitCode {
    let module_option = format!("options amd_3d_vcache x3d_mode={mode}");
    let kernel_parameter = format!("amd_3d_vcache.x3d_mode={mode}");

    match format {
        OutputFormat::Text => {
            println!("module option: {module_option}");
            println!("kernel parameter: {kernel_parameter}");
        }
        OutputFormat::Json => print_json(&ConfigResponse {
            schema_version: JSON_SCHEMA_VERSION,
            command: "config print",
            mode: mode.as_str(),
            module_option,
            kernel_parameter,
        }),
    }
    ExitCode::SUCCESS
}

fn collect_x3d_info(controller: &SysfsController, paths: &SystemPaths) -> X3dInfo {
    let driver_module_loaded = paths.sys("module/amd_3d_vcache").exists();

    match controller.status() {
        Ok(status) => X3dInfo {
            supported: true,
            driver_kind: driver_kind(driver_module_loaded, true),
            mode: Some(status.mode.as_str()),
            attribute_path: Some(status.attribute_path.display().to_string()),
            write_access: Some(controller.check_write_access().is_ok()),
            issue: None,
        },
        Err(error) => X3dInfo {
            supported: false,
            driver_kind: driver_kind(driver_module_loaded, false),
            mode: None,
            attribute_path: None,
            write_access: None,
            issue: Some(error_detail(&error)),
        },
    }
}

fn collect_topology(paths: &SystemPaths) -> Vec<CpuTopology> {
    numbered_children(&paths.sys("devices/system/cpu"), "cpu")
        .into_iter()
        .map(|(cpu, path)| {
            let topology = path.join("topology");
            CpuTopology {
                cpu,
                package_id: read_trimmed(topology.join("physical_package_id")),
                die_id: read_trimmed(topology.join("die_id")),
                core_id: read_trimmed(topology.join("core_id")),
                thread_siblings: read_trimmed(topology.join("thread_siblings_list")),
            }
        })
        .collect()
}

fn collect_l3_caches(paths: &SystemPaths, topology: &[CpuTopology]) -> Vec<L3Cache> {
    let mut caches = BTreeMap::new();

    for cpu in topology {
        let cache_root = paths
            .sys("devices/system/cpu")
            .join(format!("cpu{}", cpu.cpu))
            .join("cache");

        for (_, cache) in numbered_children(&cache_root, "index") {
            if read_trimmed(cache.join("level")).as_deref() != Some("3") {
                continue;
            }
            let Some(shared_cpus) = read_trimmed(cache.join("shared_cpu_list")) else {
                continue;
            };
            caches
                .entry(shared_cpus.clone())
                .or_insert_with(|| L3Cache {
                    size: read_trimmed(cache.join("size")),
                    shared_cpus,
                });
        }
    }

    caches.into_values().collect()
}

fn collect_amd_pstate_info(paths: &SystemPaths) -> Option<AmdPstateInfo> {
    let root = paths.sys("devices/system/cpu/amd_pstate");
    if !root.exists() {
        return None;
    }

    let policies = numbered_children(&paths.sys("devices/system/cpu/cpufreq"), "policy")
        .into_iter()
        .map(|(policy, path)| CpuPolicy {
            policy,
            cpus: read_trimmed(path.join("related_cpus")),
            driver: read_trimmed(path.join("scaling_driver")),
            governor: read_trimmed(path.join("scaling_governor")),
            energy_performance_preference: read_trimmed(path.join("energy_performance_preference")),
            current_frequency_khz: read_trimmed(path.join("scaling_cur_freq")),
            minimum_frequency_khz: read_trimmed(path.join("scaling_min_freq")),
            maximum_frequency_khz: read_trimmed(path.join("scaling_max_freq")),
            preferred_core_enabled: read_trimmed(path.join("amd_pstate_hw_prefcore")),
            preferred_core_ranking: read_trimmed(path.join("amd_pstate_prefcore_ranking")),
        })
        .collect();

    Some(AmdPstateInfo {
        status: read_trimmed(root.join("status")),
        prefcore: read_trimmed(root.join("prefcore")),
        dynamic_epp: read_trimmed(root.join("dynamic_epp")),
        policies,
    })
}

fn print_info_text(info: &InfoResponse) {
    println!(
        "kernel: {}",
        info.system.kernel_release.as_deref().unwrap_or("unknown")
    );
    println!("architecture: {}", info.system.architecture);
    println!(
        "cpu: {}",
        info.cpu.model_name.as_deref().unwrap_or("unknown")
    );
    println!("logical CPUs: {}", info.cpu.discovered_cpu_count);
    println!("L3 caches: {}", info.l3_caches.len());
    println!("x3d supported: {}", yes_no(info.x3d.supported));
    if let Some(mode) = info.x3d.mode {
        println!("x3d mode: {mode}");
    }
    if let Some(pstate) = &info.amd_pstate {
        println!(
            "amd-pstate: {}",
            pstate.status.as_deref().unwrap_or("unknown")
        );
        println!("cpu policies: {}", pstate.policies.len());
    }
}

fn print_status(format: OutputFormat, command: &'static str, status: &Status) {
    match format {
        OutputFormat::Text => println!("mode: {}", status.mode),
        OutputFormat::Json => print_json(&StatusResponse {
            schema_version: JSON_SCHEMA_VERSION,
            command,
            supported: true,
            mode: status.mode.as_str(),
            attribute_path: status.attribute_path.display().to_string(),
        }),
    }
}

fn print_watch_event(format: OutputFormat, event: &'static str, mode: X3dMode) {
    match format {
        OutputFormat::Text => {
            println!("mode: {mode}");
            io::stdout().flush().expect("writable stdout");
        }
        OutputFormat::Json => print_json(&WatchResponse {
            schema_version: JSON_SCHEMA_VERSION,
            command: "watch",
            event,
            mode: mode.as_str(),
        }),
    }
}

fn print_error(format: OutputFormat, error: &Error) -> ExitCode {
    match format {
        OutputFormat::Text => eprintln!("x3dctl: {error}"),
        OutputFormat::Json => print_json(&ErrorResponse {
            schema_version: JSON_SCHEMA_VERSION,
            ok: false,
            error: error_detail(error),
        }),
    }
    ExitCode::FAILURE
}

fn error_detail(error: &Error) -> ErrorDetail {
    ErrorDetail {
        code: error.code(),
        message: error.to_string(),
    }
}

fn print_json(value: &impl Serialize) {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    write_json(&mut output, value);
}

fn write_json(mut output: &mut impl Write, value: &impl Serialize) {
    // A downstream command may intentionally close a pipeline early (for
    // example, `x3dctl info --json | head`). Treat that as normal completion
    // instead of panicking on EPIPE.
    if serde_json::to_writer(&mut output, value).is_ok() {
        let _ = writeln!(output);
        let _ = output.flush();
    }
}

fn numbered_children(directory: &Path, prefix: &str) -> Vec<(u32, std::path::PathBuf)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut children = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let suffix = name.to_str()?.strip_prefix(prefix)?;
            let number = suffix.parse().ok()?;
            Some((number, entry.path()))
        })
        .collect::<Vec<_>>();
    children.sort_by_key(|(number, _)| *number);
    children
}

fn cpuinfo_value(paths: &SystemPaths, field: &str) -> Option<String> {
    let contents = fs::read_to_string(paths.proc("cpuinfo")).ok()?;
    contents.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == field).then(|| value.trim().to_owned())
    })
}

fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_owned())
}

fn driver_kind(driver_module_loaded: bool, driver_available: bool) -> &'static str {
    if driver_module_loaded {
        "module"
    } else if driver_available {
        "built_in"
    } else {
        "not_detected"
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn positive_interval(value: &str) -> Result<Duration, String> {
    let seconds = value
        .parse::<f64>()
        .map_err(|_| "interval must be a positive number of seconds".to_owned())?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err("interval must be a positive number of seconds".to_owned());
    }

    Duration::try_from_secs_f64(seconds)
        .map_err(|_| "interval is too large to represent as a duration".to_owned())
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::{self, Write},
    };

    use tempfile::TempDir;

    use super::{SysfsController, SystemPaths, collect_info, write_json};

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn write_file(root: &std::path::Path, path: &str, contents: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("file parent")).expect("parent directory");
        fs::write(path, contents).expect("fixture file");
    }

    #[test]
    fn collects_a_complete_read_only_snapshot_from_fixture_roots() {
        let tree = TempDir::new().expect("temporary fixture");
        let sys = tree.path().join("sys");
        let proc = tree.path().join("proc");
        let paths = SystemPaths {
            sys: sys.clone(),
            proc,
        };

        write_file(&paths.proc, "sys/kernel/osrelease", "6.13.0-test\n");
        write_file(
            &paths.proc,
            "cpuinfo",
            "vendor_id\t: AuthenticAMD\nmodel name\t: Test X3D\n",
        );
        write_file(
            &sys,
            "bus/platform/drivers/amd_x3d_vcache/AMDI0101:00/amd_x3d_mode",
            "cache\n",
        );
        write_file(&sys, "devices/system/cpu/online", "0-1\n");
        for cpu in [0, 1] {
            let base = format!("devices/system/cpu/cpu{cpu}");
            write_file(&sys, &format!("{base}/topology/physical_package_id"), "0\n");
            write_file(&sys, &format!("{base}/topology/die_id"), "0\n");
            write_file(
                &sys,
                &format!("{base}/topology/core_id"),
                &format!("{cpu}\n"),
            );
            write_file(
                &sys,
                &format!("{base}/topology/thread_siblings_list"),
                &format!("{cpu}\n"),
            );
            write_file(
                &sys,
                &format!("{base}/cache/index2/shared_cpu_list"),
                "0-1\n",
            );
            write_file(&sys, &format!("{base}/cache/index2/level"), "3\n");
            write_file(&sys, &format!("{base}/cache/index2/size"), "64M\n");
        }
        write_file(&sys, "devices/system/cpu/amd_pstate/status", "active\n");
        write_file(&sys, "devices/system/cpu/amd_pstate/prefcore", "enabled\n");
        write_file(
            &sys,
            "devices/system/cpu/cpufreq/policy0/scaling_driver",
            "amd-pstate-epp\n",
        );
        write_file(
            &sys,
            "devices/system/cpu/cpufreq/policy0/scaling_governor",
            "performance\n",
        );

        let controller = SysfsController::at(&sys);
        let info = collect_info(&controller, &paths);

        assert_eq!(info.system.kernel_release.as_deref(), Some("6.13.0-test"));
        assert_eq!(info.cpu.model_name.as_deref(), Some("Test X3D"));
        assert!(info.x3d.supported);
        assert_eq!(info.x3d.mode, Some("cache"));
        assert_eq!(info.topology.len(), 2);
        assert_eq!(info.l3_caches.len(), 1);
        assert_eq!(info.amd_pstate.expect("AMD P-State info").policies.len(), 1);
    }

    #[test]
    fn json_output_tolerates_a_closed_pipeline() {
        write_json(&mut BrokenPipeWriter, &serde_json::json!({"ok": true}));
    }
}
