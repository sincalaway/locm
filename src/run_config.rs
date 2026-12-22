use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    path::Path,
    process::Command,
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunPreferences {
    pub context: String,
    pub flash_attention: String,
    pub kv_cache_q8: bool,
    pub lan_access: bool,
    pub auto_restart: bool,
    /// 显卡层数：auto（交给 llama-server 按显存自动适配）、cpu（不用显卡）、all（尽量全部放显卡）
    /// 或 1–999 的整数。旧设置没有此字段时为 auto。
    #[serde(default = "default_gpu_layers")]
    pub gpu_layers: String,
    /// 额外启动参数（高级），只允许当前 llama-server `--help` 中列出的选项。
    #[serde(default)]
    pub extra_args: String,
}

fn default_gpu_layers() -> String {
    "auto".to_string()
}

/// 由 loCMD 自己管理、不允许在额外参数里覆盖的选项。
const MANAGED_OPTIONS: &[&str] = &[
    "-m",
    "--model",
    "-mu",
    "--model-url",
    "-hf",
    "-hfr",
    "--hf-repo",
    "--host",
    "--port",
    "--path",
    "--api-key",
    "--api-key-file",
    "--ssl-key-file",
    "--ssl-cert-file",
    "-ngl",
    "--gpu-layers",
    "--n-gpu-layers",
    "-c",
    "--ctx-size",
    "-fa",
    "--flash-attn",
    "-ctk",
    "--cache-type-k",
    "-ctv",
    "--cache-type-v",
    "--log-file",
    "--slot-save-path",
    "--media-path",
];
const MAX_EXTRA_ARGS: usize = 48;

impl Default for RunPreferences {
    fn default() -> Self {
        Self {
            context: "auto".to_string(),
            flash_attention: "auto".to_string(),
            kv_cache_q8: false,
            lan_access: false,
            auto_restart: false,
            gpu_layers: default_gpu_layers(),
            extra_args: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerCapabilities {
    pub model: bool,
    pub host: bool,
    pub port: bool,
    pub ctx_size: bool,
    pub flash_attention: bool,
    pub cache_type_k: bool,
    pub cache_type_v: bool,
    pub n_gpu_layers: bool,
    pub reasoning: bool,
    pub jinja: bool,
    /// `--n-gpu-layers` 接受 auto/all（较新的 llama.cpp）。
    #[serde(default)]
    pub n_gpu_layers_auto: bool,
    /// `--help` 中出现的全部选项，用于校验额外启动参数。
    #[serde(default)]
    pub options: Vec<String>,
}

fn collect_options(help: &str) -> Vec<String> {
    let mut options: Vec<String> = help
        .lines()
        .flat_map(|line| {
            line.split(|character: char| character.is_whitespace() || character == ',')
                .map(|token| {
                    token
                        .trim_matches(['[', ']', '=', '|'])
                        .split('=')
                        .next()
                        .unwrap_or_default()
                        .to_string()
                })
                .collect::<Vec<_>>()
        })
        .filter(|token| {
            token.starts_with('-')
                && token.len() > 1
                && token != "--"
                && token
                    .trim_start_matches('-')
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_alphabetic())
                && token
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-')
        })
        .collect();
    options.sort();
    options.dedup();
    options
}

fn gpu_layers_line_mentions_auto(help: &str) -> bool {
    help.lines().any(|line| {
        line.contains("--n-gpu-layers") && line.contains("'auto'") && line.contains("'all'")
    })
}

/// 把额外参数文本拆成参数列表：空白分隔，支持成对的双引号；不经过 shell。
pub fn split_extra_args(text: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    for character in text.chars() {
        match character {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    args.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            '\0' | '\n' | '\r' => return Err("额外参数不能包含控制字符".to_string()),
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if in_quotes {
        return Err("额外参数的双引号没有成对".to_string());
    }
    if has_token {
        args.push(current);
    }
    if args.len() > MAX_EXTRA_ARGS {
        return Err(format!("额外参数最多 {MAX_EXTRA_ARGS} 项"));
    }
    Ok(args)
}

/// 校验额外参数：选项必须出现在当前 llama-server 的 `--help` 中，且不能覆盖 loCMD 管理的选项。
pub fn validate_extra_args(
    text: &str,
    capabilities: &ServerCapabilities,
) -> Result<Vec<String>, String> {
    let args = split_extra_args(text)?;
    for arg in &args {
        if arg.len() > 512 {
            return Err("单个额外参数过长".to_string());
        }
        let looks_like_option = arg.starts_with('-')
            && arg
                .trim_start_matches('-')
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_alphabetic());
        if !looks_like_option {
            continue;
        }
        let name = arg.split('=').next().unwrap_or_default();
        if MANAGED_OPTIONS.contains(&name) {
            return Err(format!(
                "额外参数不能包含 {name}；模型、地址、端口、显卡层数、上下文和缓存类型请在界面中设置"
            ));
        }
        if !capabilities.options.iter().any(|option| option == name) {
            return Err(format!(
                "当前 llama-server 的 --help 没有列出 {name}；为避免启动失败，未传递"
            ));
        }
    }
    Ok(args)
}

fn has_option(help: &str, option: &str) -> bool {
    help.lines().any(|line| {
        line.split(|character: char| character.is_whitespace() || character == ',')
            .any(|token| {
                token
                    .trim_matches(['[', ']', '='])
                    .split('=')
                    .next()
                    .unwrap_or_default()
                    == option
            })
    })
}

pub fn parse_capabilities(help: &str) -> ServerCapabilities {
    ServerCapabilities {
        model: has_option(help, "--model"),
        host: has_option(help, "--host"),
        port: has_option(help, "--port"),
        ctx_size: has_option(help, "--ctx-size"),
        flash_attention: has_option(help, "--flash-attn"),
        cache_type_k: has_option(help, "--cache-type-k"),
        cache_type_v: has_option(help, "--cache-type-v"),
        n_gpu_layers: has_option(help, "--n-gpu-layers"),
        reasoning: has_option(help, "--reasoning"),
        jinja: has_option(help, "--jinja"),
        n_gpu_layers_auto: gpu_layers_line_mentions_auto(help),
        options: collect_options(help),
    }
}

pub fn probe_capabilities(executable: &Path) -> Result<ServerCapabilities, String> {
    let mut command = Command::new(executable);
    command.arg("--help");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法读取 llama-server 参数能力：{error}"))?;
    let mut help = String::from_utf8_lossy(&output.stdout).into_owned();
    help.push_str(&String::from_utf8_lossy(&output.stderr));
    if help.trim().is_empty() {
        return Err(format!(
            "llama-server --help 未返回参数说明（退出状态：{}）",
            output.status
        ));
    }
    let capabilities = parse_capabilities(&help);
    if !capabilities.model || !capabilities.host || !capabilities.port {
        return Err(
            "当前 llama-server 未在 --help 中确认 --model、--host 与 --port；为避免错误启动，不能启动服务"
                .to_string(),
        );
    }
    Ok(capabilities)
}

pub fn build_server_args(
    model_path: &Path,
    host: &str,
    port: u16,
    preferences: &RunPreferences,
    capabilities: &ServerCapabilities,
) -> Result<Vec<OsString>, String> {
    if !capabilities.model || !capabilities.host || !capabilities.port {
        return Err("当前 llama-server 不支持已核实的 --model/--host/--port 参数".to_string());
    }
    let mut args = vec![
        OsString::from("--model"),
        model_path.as_os_str().to_os_string(),
        OsString::from("--host"),
        OsString::from(host),
        OsString::from("--port"),
        OsString::from(port.to_string()),
    ];
    match gpu_layers_argument(&preferences.gpu_layers, capabilities)? {
        Some(value) => args.extend([OsString::from("--n-gpu-layers"), OsString::from(value)]),
        None => {}
    }
    if capabilities.jinja {
        args.push(OsString::from("--jinja"));
    }

    match preferences.context.as_str() {
        "auto" => {}
        "8192" | "16384" | "32768" | "65536" => {
            if !capabilities.ctx_size {
                return Err("当前 llama-server 不支持 --ctx-size；请改用“自动”上下文".to_string());
            }
            args.extend([
                OsString::from("--ctx-size"),
                OsString::from(&preferences.context),
            ]);
        }
        _ => return Err("上下文选项无效".to_string()),
    }

    match preferences.flash_attention.as_str() {
        "auto" => {}
        "on" | "off" => {
            if !capabilities.flash_attention {
                return Err(
                    "当前 llama-server 不支持 --flash-attn；此选项已禁用，未传递该参数".to_string(),
                );
            }
            args.extend([
                OsString::from("--flash-attn"),
                OsString::from(&preferences.flash_attention),
            ]);
        }
        _ => return Err("Flash Attention 选项无效".to_string()),
    }

    if preferences.kv_cache_q8 {
        if !capabilities.cache_type_k || !capabilities.cache_type_v {
            return Err(
                "当前 llama-server 未同时支持 --cache-type-k 与 --cache-type-v；Q8 KV 缓存不可用"
                    .to_string(),
            );
        }
        args.extend([
            OsString::from("--cache-type-k"),
            OsString::from("q8_0"),
            OsString::from("--cache-type-v"),
            OsString::from("q8_0"),
        ]);
    }
    if !preferences.extra_args.trim().is_empty() {
        args.extend(
            validate_extra_args(&preferences.extra_args, capabilities)?
                .into_iter()
                .map(OsString::from),
        );
    }
    Ok(args)
}

/// 显卡层数参数。v0.2.x 总是传 `--n-gpu-layers 0`，即使用户装的是 GPU 版引擎也只用 CPU；
/// 现在默认 auto：较新的 llama-server 自身默认就是 auto（并按显存自动适配），所以不额外传参。
fn gpu_layers_argument(
    value: &str,
    capabilities: &ServerCapabilities,
) -> Result<Option<String>, String> {
    let value = value.trim();
    if value.is_empty() || value == "auto" {
        return Ok(None);
    }
    if !capabilities.n_gpu_layers {
        return Err("当前 llama-server 不支持 --n-gpu-layers；请把显卡层数设为“自动”".to_string());
    }
    match value {
        "cpu" | "0" => Ok(Some("0".to_string())),
        "all" => Ok(Some(if capabilities.n_gpu_layers_auto {
            "all".to_string()
        } else {
            "999".to_string()
        })),
        number => match number.parse::<u16>() {
            Ok(layers) if (1..=999).contains(&layers) => Ok(Some(layers.to_string())),
            _ => Err("显卡层数必须是 自动、仅 CPU、全部 或 1–999 的整数".to_string()),
        },
    }
}

pub fn private_ipv4_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => ip.is_private() && !ip.is_loopback() && !ip.is_link_local(),
        IpAddr::V6(_) => false,
    }
}

/// Finds the private IPv4 interface chosen by the OS route table without sending a packet.
pub fn lan_bind_host() -> Result<String, String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .map_err(|error| format!("无法查找局域网接口：{error}"))?;
    socket
        .connect((Ipv4Addr::new(192, 0, 2, 1), 9))
        .map_err(|error| format!("无法选择局域网接口：{error}"))?;
    let address = socket
        .local_addr()
        .map_err(|error| format!("无法读取局域网接口地址：{error}"))?
        .ip();
    if !private_ipv4_address(address) {
        return Err(
            "未找到可用的私有 IPv4 局域网地址；为避免绑定公网或所有网卡，服务仍保持未启动"
                .to_string(),
        );
    }
    Ok(address.to_string())
}

pub fn args_as_strings(args: &[OsString]) -> Vec<String> {
    args.iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};
    use tempfile::tempdir;

    const FULL_HELP: &str = "--model FNAME\n--host HOST\n--port PORT\n-c, --ctx-size N\n-fa, --flash-attn [on|off|auto]\n-ctk, --cache-type-k TYPE\n-ctv, --cache-type-v TYPE\n-ngl, --n-gpu-layers N\n-rea, --reasoning [on|off|auto]\n-j, --jinja\n";

    #[test]
    fn only_exact_help_options_are_detected() {
        let capabilities = parse_capabilities(FULL_HELP);
        assert!(capabilities.host && capabilities.port && capabilities.ctx_size);
        assert!(capabilities.flash_attention && capabilities.cache_type_k);
        assert!(capabilities.cache_type_v && capabilities.n_gpu_layers && capabilities.reasoning);
        assert!(capabilities.jinja);
        let missing =
            parse_capabilities("--host HOST\n--port PORT\n--ctx-size N\n--flash-attention on\n");
        assert!(!missing.flash_attention);
        assert!(!missing.cache_type_k && !missing.cache_type_v);
        assert!(!missing.jinja);
        let equals_form = parse_capabilities(
            "--model=FILE\n--host=HOST\n--port=PORT\n--ctx-size=SIZE\n--flash-attn=MODE\n--cache-type-k=TYPE\n--cache-type-v=TYPE\n",
        );
        assert!(equals_form.model && equals_form.host && equals_form.port);
        assert!(equals_form.ctx_size && equals_form.flash_attention);
        assert!(equals_form.cache_type_k && equals_form.cache_type_v);
        assert!(!parse_capabilities("--ctx-size-extra N").ctx_size);
    }

    #[test]
    fn launch_arguments_include_only_supported_requested_options() {
        let capabilities = parse_capabilities(FULL_HELP);
        let preferences = RunPreferences {
            context: "32768".to_string(),
            flash_attention: "on".to_string(),
            kv_cache_q8: true,
            lan_access: true,
            auto_restart: true,
            ..RunPreferences::default()
        };
        let args = build_server_args(
            Path::new("/models/model with spaces.gguf"),
            "192.168.1.17",
            8666,
            &preferences,
            &capabilities,
        )
        .unwrap();
        assert_eq!(
            args_as_strings(&args),
            [
                "--model",
                "/models/model with spaces.gguf",
                "--host",
                "192.168.1.17",
                "--port",
                "8666",
                "--jinja",
                "--ctx-size",
                "32768",
                "--flash-attn",
                "on",
                "--cache-type-k",
                "q8_0",
                "--cache-type-v",
                "q8_0",
            ]
        );
    }

    #[test]
    fn default_preferences_stay_loopback_and_leave_context_to_the_model() {
        let preferences = RunPreferences::default();
        assert!(!preferences.lan_access);
        assert_eq!(preferences.context, "auto");
        assert!(!preferences.kv_cache_q8);
        let capabilities = parse_capabilities(FULL_HELP);
        let args = build_server_args(
            Path::new("/models/default.gguf"),
            "127.0.0.1",
            8666,
            &preferences,
            &capabilities,
        )
        .unwrap();
        let args = args_as_strings(&args);
        assert!(args.windows(2).any(|pair| pair == ["--host", "127.0.0.1"]));
        assert!(!args.iter().any(|arg| arg == "--ctx-size"));
        assert!(!args.iter().any(|arg| arg == "--flash-attn"));
        assert!(!args.iter().any(|arg| arg == "--cache-type-k"));
        assert!(!args.iter().any(|arg| arg == "--cache-type-v"));
    }

    #[test]
    fn unsupported_flags_are_never_silently_passed() {
        let capabilities = parse_capabilities("--model FNAME\n--host HOST\n--port PORT\n");
        let mut preferences = RunPreferences::default();
        preferences.context = "8192".to_string();
        assert!(build_server_args(
            Path::new("m.gguf"),
            "127.0.0.1",
            8666,
            &preferences,
            &capabilities
        )
        .unwrap_err()
        .contains("不支持 --ctx-size"));
        preferences.context = "auto".to_string();
        preferences.flash_attention = "on".to_string();
        assert!(build_server_args(
            Path::new("m.gguf"),
            "127.0.0.1",
            8666,
            &preferences,
            &capabilities
        )
        .unwrap_err()
        .contains("不支持 --flash-attn"));
        preferences.flash_attention = "auto".to_string();
        preferences.kv_cache_q8 = true;
        assert!(build_server_args(
            Path::new("m.gguf"),
            "127.0.0.1",
            8666,
            &preferences,
            &capabilities
        )
        .unwrap_err()
        .contains("Q8 KV 缓存不可用"));
    }

    #[cfg(unix)]
    #[test]
    fn fake_server_help_probe_and_process_capture_the_exact_launch_arguments() {
        let directory = tempdir().unwrap();
        let fake_server = directory.path().join("fake-llama-server.sh");
        let captured = directory.path().join("captured-args.txt");
        fs::write(
            &fake_server,
            format!(
                "#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then\n  printf '%s\\n' '{}'\n  exit 0\nfi\nprintf '%s\\n' \"$@\" > \"$CAPTURE_ARGS\"\n",
                FULL_HELP.lines().collect::<Vec<_>>().join("' '")
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake_server, fs::Permissions::from_mode(0o755)).unwrap();

        let capabilities = probe_capabilities(&fake_server).unwrap();
        let preferences = RunPreferences {
            context: "16384".to_string(),
            flash_attention: "off".to_string(),
            kv_cache_q8: true,
            lan_access: false,
            auto_restart: false,
            ..RunPreferences::default()
        };
        let args = build_server_args(
            Path::new("/tmp/fake model.gguf"),
            "127.0.0.1",
            8666,
            &preferences,
            &capabilities,
        )
        .unwrap();
        let status = Command::new(&fake_server)
            .args(&args)
            .env("CAPTURE_ARGS", &captured)
            .status()
            .unwrap();
        assert!(status.success());
        let observed: Vec<String> = fs::read_to_string(captured)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(observed, args_as_strings(&args));
        assert!(observed
            .windows(2)
            .any(|pair| pair == ["--ctx-size", "16384"]));
        assert!(observed
            .windows(2)
            .any(|pair| pair == ["--flash-attn", "off"]));
        assert!(observed
            .windows(2)
            .any(|pair| pair == ["--cache-type-k", "q8_0"]));
        assert!(observed
            .windows(2)
            .any(|pair| pair == ["--cache-type-v", "q8_0"]));
    }

    const NEW_HELP: &str = "--model FNAME\n--host HOST\n--port PORT\n-ngl, --gpu-layers, --n-gpu-layers N   max. number of layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)\n-fit, --fit [on|off]\n-t, --threads N\n--mlock\n-np, --parallel N\n";

    fn args_for(preferences: &RunPreferences, help: &str) -> Result<Vec<String>, String> {
        build_server_args(
            Path::new("m.gguf"),
            "127.0.0.1",
            8666,
            preferences,
            &parse_capabilities(help),
        )
        .map(|args| args_as_strings(&args))
    }

    #[test]
    fn gpu_layers_default_to_auto_and_no_longer_force_cpu() {
        let args = args_for(&RunPreferences::default(), NEW_HELP).unwrap();
        assert!(!args.iter().any(|arg| arg == "--n-gpu-layers"));
        let args = args_for(&RunPreferences::default(), FULL_HELP).unwrap();
        assert!(!args.iter().any(|arg| arg == "--n-gpu-layers"));
    }

    #[test]
    fn gpu_layer_choices_map_to_verified_values() {
        let mut preferences = RunPreferences::default();
        preferences.gpu_layers = "cpu".into();
        assert!(args_for(&preferences, NEW_HELP)
            .unwrap()
            .windows(2)
            .any(|pair| pair == ["--n-gpu-layers", "0"]));
        preferences.gpu_layers = "all".into();
        assert!(args_for(&preferences, NEW_HELP)
            .unwrap()
            .windows(2)
            .any(|pair| pair == ["--n-gpu-layers", "all"]));
        assert!(args_for(&preferences, FULL_HELP)
            .unwrap()
            .windows(2)
            .any(|pair| pair == ["--n-gpu-layers", "999"]));
        preferences.gpu_layers = "24".into();
        assert!(args_for(&preferences, NEW_HELP)
            .unwrap()
            .windows(2)
            .any(|pair| pair == ["--n-gpu-layers", "24"]));
        preferences.gpu_layers = "0x10".into();
        assert!(args_for(&preferences, NEW_HELP).is_err());
        preferences.gpu_layers = "24".into();
        assert!(args_for(&preferences, "--model F\n--host H\n--port P\n").is_err());
    }

    #[test]
    fn old_saved_preferences_deserialize_with_auto_gpu_layers() {
        let preferences: RunPreferences = serde_json::from_str(
            r#"{"context":"auto","flashAttention":"auto","kvCacheQ8":false,"lanAccess":false,"autoRestart":false}"#,
        )
        .unwrap();
        assert_eq!(preferences.gpu_layers, "auto");
        assert!(preferences.extra_args.is_empty());
    }

    #[test]
    fn extra_args_are_limited_to_help_listed_unmanaged_options() {
        let mut preferences = RunPreferences::default();
        preferences.extra_args = "-t 8 --mlock --parallel 2".into();
        let args = args_for(&preferences, NEW_HELP).unwrap();
        assert!(args.ends_with(&[
            "-t".to_string(),
            "8".to_string(),
            "--mlock".to_string(),
            "--parallel".to_string(),
            "2".to_string()
        ]));
        preferences.extra_args = "--port 9999".into();
        assert!(args_for(&preferences, NEW_HELP)
            .unwrap_err()
            .contains("--port"));
        preferences.extra_args = "--model=evil.gguf".into();
        assert!(args_for(&preferences, NEW_HELP).is_err());
        preferences.extra_args = "--not-a-real-flag".into();
        assert!(args_for(&preferences, NEW_HELP)
            .unwrap_err()
            .contains("--help 没有列出"));
        preferences.extra_args = "--threads \"8".into();
        assert!(args_for(&preferences, NEW_HELP).is_err());
        assert_eq!(
            split_extra_args(r#"--alias "my model"  -t 4"#).unwrap(),
            vec!["--alias", "my model", "-t", "4"]
        );
    }

    #[test]
    fn lan_binding_accepts_only_private_ipv4() {
        assert!(private_ipv4_address("192.168.1.2".parse().unwrap()));
        assert!(private_ipv4_address("10.1.2.3".parse().unwrap()));
        assert!(!private_ipv4_address("127.0.0.1".parse().unwrap()));
        assert!(!private_ipv4_address("8.8.8.8".parse().unwrap()));
        assert!(!private_ipv4_address("fe80::1".parse().unwrap()));
    }
}
