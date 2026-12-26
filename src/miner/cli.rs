//! The `z0-miner` command line: mine on a z0 pool, list devices, benchmark.
//!
//! ```text
//! z0-miner --address <your z01 address> [--rig NAME] [--engine auto]      (mainnet pool, defaults)
//! z0-miner --pool HOST:9933 --pool-cert-sha256 <hex> --token <token> --account <worker-id>.<rig>
//! z0-miner devices [--json]
//! z0-miner benchmark [--engine all] [--duration 10] [--json]
//! ```

use super::{fee, monitor, telemetry, ui};
use std::io::IsTerminal;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use engine_cpu::MinerEngine;
use serde::Serialize;

use super::bench::{self, BenchOptions, BenchResult, Mode};
use super::engines::{self, Built, EngineChoice, EngineKind, EngineOptions};
use super::MinerStats;

#[derive(Parser, Debug)]
#[command(
    name = "z0-miner",
    version,
    about = "z0 QPoW miner: Quantus-compatible work with the z0 commitment in the nonce (CPU, NVIDIA CUDA, wgpu for AMD/Intel/Apple/NVIDIA)"
)]
#[command(args_conflicts_with_subcommands = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    mine: MineArgs,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// List the devices each engine can mine on (indices for --devices).
    Devices {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Measure the raw hashrate per engine and device, with and without the z0 nonce prefix.
    Benchmark(BenchArgs),
    /// Compare each visible CUDA device against the CPU reference and known test vectors.
    #[cfg(feature = "cuda")]
    Selftest,
}

#[derive(Args, Debug, Clone)]
struct EngineArgs {
    /// GPU device indices for the chosen GPU engine, comma separated (see `z0-miner devices`).
    /// Default: every discrete GPU the engine selects by itself.
    #[arg(long, value_delimiter = ',')]
    devices: Option<Vec<usize>>,
    /// CPU worker threads. With `--engine cpu` the default is every logical core; with a GPU
    /// engine CPU workers are added only when this is given.
    #[arg(long)]
    cpu_workers: Option<usize>,
    /// Nonces per GPU launch (default 8388608 for cuda, 4194304 for wgpu).
    #[arg(long, alias = "cuda-batch")]
    gpu_batch: Option<u32>,
    /// wgpu: also use integrated GPUs when a discrete GPU is present.
    #[arg(long)]
    allow_integrated: bool,
    /// Pause between GPU launches in milliseconds (keeps a desktop usable).
    #[arg(long, default_value = "0")]
    gpu_throttle_ms: u64,
}

impl EngineArgs {
    fn options(&self) -> EngineOptions {
        EngineOptions {
            cpu_workers: self.cpu_workers.filter(|n| *n > 0),
            devices: self.devices.clone(),
            gpu_batch: self.gpu_batch,
            allow_integrated: self.allow_integrated,
            throttle_ms: self.gpu_throttle_ms,
        }
    }
}

#[derive(Args, Debug)]
struct MineArgs {
    /// Suppress the startup banner.
    #[arg(long)]
    no_banner: bool,
    /// Disable ANSI colors in the banner and dashboard.
    #[arg(long)]
    no_color: bool,
    /// Electricity price in USD per kWh for the System Info estimate (default 0.10, range 0–1000).
    #[arg(long, env = "Z0_ELECTRICITY_COST_PER_KWH", value_parser = parse_electricity_cost)]
    electricity_cost: Option<f64>,
    /// Your z0 payout address. The miner registers it with the pool and mines as
    /// `<worker-id>.<rig>`; the pool pays this address in Z0. Not needed with --account.
    #[arg(long)]
    address: Option<String>,
    /// Rig name shown on the pool (with --address).
    #[arg(long, default_value = super::endpoint::DEFAULT_RIG)]
    rig: String,
    /// z0 network: main (default), test or dev. Picks the default pool.
    #[arg(long, default_value = "main")]
    network: super::endpoint::Network,
    /// Pool website: the lane address, certificate pin and token come from its /api/config.
    /// Default: the network's pool (mainnet: https://pool.z0.network).
    #[arg(long)]
    pool_site: Option<String>,
    /// Pool website, direct QUIC host:port, or explicit stratum+tcp:// or stratum+ssl:// QPoW endpoint.
    #[arg(long, visible_alias = "url", conflicts_with = "pool_site")]
    pool: Option<String>,
    /// Password for the selected Stratum pool.
    #[arg(
        long,
        visible_alias = "pass",
        env = "Z0_STRATUM_PASSWORD",
        hide_env_values = true
    )]
    password: Option<String>,
    /// The pool certificate's SHA-256 (hex), as published by the pool.
    #[arg(long, conflicts_with = "pool_cert_sha256_file")]
    pool_cert_sha256: Option<String>,
    /// File with the pool certificate's SHA-256 (the pool's tls/cert-sha256).
    #[arg(long)]
    pool_cert_sha256_file: Option<PathBuf>,
    /// The pool's miner token.
    #[arg(long, hide_env_values = true, conflicts_with = "token_file")]
    token: Option<String>,
    /// File with the pool's miner token.
    #[arg(long)]
    token_file: Option<PathBuf>,
    /// Worker name credited with this miner's shares, `<worker-id>.<rig>` (from the pool's
    /// registration). Instead of --address.
    #[arg(long, visible_alias = "user", conflicts_with = "address")]
    account: Option<String>,
    /// Engine: cpu, cuda (NVIDIA), wgpu (AMD, Intel, Apple, NVIDIA over Vulkan/DX12/Metal) or
    /// auto (cuda, else wgpu, else cpu). Without it: `--cpu-workers N` alone means CPU only,
    /// otherwise auto.
    #[arg(long)]
    engine: Option<EngineChoice>,
    #[command(flatten)]
    engines: EngineArgs,
    /// Deprecated: same as `--engine cuda` (the value is ignored: one worker per device).
    #[arg(long, default_value = "0", hide = true)]
    cuda_workers: usize,
    /// Seconds to wait before reconnecting after the pool connection drops (0 = exit instead).
    #[arg(long, default_value = "5")]
    reconnect_secs: u64,
}

fn parse_electricity_cost(value: &str) -> Result<f64, String> {
    let cost = value
        .parse::<f64>()
        .map_err(|_| "electricity cost must be a number in USD/kWh".to_owned())?;
    if cost.is_finite() && (0.0..=1000.0).contains(&cost) {
        Ok(cost)
    } else {
        Err("electricity cost must be finite and between 0 and 1000 USD/kWh".to_owned())
    }
}

#[derive(Args, Debug)]
struct BenchArgs {
    /// Engines to measure: all, auto, or a comma separated list of cpu, cuda, wgpu.
    #[arg(long, default_value = "all")]
    engine: String,
    #[command(flatten)]
    engines: EngineArgs,
    /// Seconds measured per device and mode.
    #[arg(long, default_value = "10")]
    duration: f64,
    /// Seconds of unmeasured warm-up per device and mode.
    #[arg(long, default_value = "2")]
    warmup: f64,
    /// Measure only the z0-prefix mode (skip the free-nonce run).
    #[arg(long, conflicts_with = "only_free")]
    only_prefix: bool,
    /// Measure only the free-nonce mode.
    #[arg(long)]
    only_free: bool,
    /// Search with a real share target (one hit per this many hashes) and verify every hit on
    /// the CPU. Default: an unreachable target.
    #[arg(long)]
    share_difficulty: Option<u64>,
    /// Print JSON (one document) instead of the table.
    #[arg(long)]
    json: bool,
    /// Also write the JSON document to this file.
    #[arg(long)]
    output: Option<PathBuf>,
}

type EngineList = (Vec<Built>, Vec<(EngineKind, String)>);

fn engine_list(spec: &str, opts: &EngineOptions) -> anyhow::Result<EngineList> {
    let mut built = Vec::new();
    let mut unavailable = Vec::new();
    let spec = spec.to_ascii_lowercase();
    if spec == "auto" {
        built.push(engines::build_auto(opts));
        return Ok((built, unavailable));
    }
    let kinds: Vec<EngineKind> = if spec == "all" {
        vec![EngineKind::Cpu, EngineKind::Cuda, EngineKind::Wgpu]
    } else {
        spec.split(',')
            .map(|s| match s.trim().parse::<EngineChoice>() {
                Ok(EngineChoice::Only(k)) => Ok(k),
                Ok(EngineChoice::Auto) => Err(anyhow::anyhow!(
                    "auto cannot be combined with other engines"
                )),
                Err(e) => Err(anyhow::anyhow!(e)),
            })
            .collect::<anyhow::Result<_>>()?
    };
    for kind in kinds {
        match engines::build(kind, opts) {
            Ok(b) => built.push(b),
            Err(e) => unavailable.push((kind, e.to_string())),
        }
    }
    Ok((built, unavailable))
}

#[derive(Serialize)]
struct PrefixCost {
    engine: EngineKind,
    device_index: usize,
    device: String,
    free_hashrate: f64,
    prefix_hashrate: f64,
    /// prefix / free; 1.0 means the z0 prefix costs nothing.
    ratio: f64,
}

#[derive(Serialize)]
struct BenchReport {
    miner: String,
    os: &'static str,
    arch: &'static str,
    duration_secs: f64,
    share_difficulty: Option<u64>,
    results: Vec<BenchResult>,
    prefix_cost: Vec<PrefixCost>,
    unavailable: Vec<(EngineKind, String)>,
}

fn benchmark(args: BenchArgs) -> anyhow::Result<()> {
    anyhow::ensure!(
        args.duration > 0.0 && args.duration.is_finite() && args.warmup >= 0.0,
        "bad --duration or --warmup"
    );
    let (built, unavailable) = engine_list(&args.engine, &args.engines.options())?;
    let modes = match (args.only_free, args.only_prefix) {
        (true, _) => vec![Mode::Free],
        (_, true) => vec![Mode::Prefix],
        _ => vec![Mode::Free, Mode::Prefix],
    };
    let opts = BenchOptions {
        duration: Duration::from_secs_f64(args.duration),
        warmup: Duration::from_secs_f64(args.warmup),
        modes,
        share_difficulty: args.share_difficulty.filter(|d| *d > 0),
    };
    let mut results = Vec::new();
    for b in &built {
        log::info!(
            "benchmarking {} ({} device(s), {} worker(s))",
            b.kind.as_str(),
            b.devices.len().max(1),
            b.workers
        );
        results.extend(bench::run(b, &opts));
    }
    let mut prefix_cost = Vec::new();
    for free in results.iter().filter(|r| r.mode == Mode::Free) {
        if let Some(p) = results.iter().find(|r| {
            r.mode == Mode::Prefix && r.engine == free.engine && r.device_index == free.device_index
        }) {
            prefix_cost.push(PrefixCost {
                engine: free.engine,
                device_index: free.device_index,
                device: free.device.clone(),
                free_hashrate: free.hashrate,
                prefix_hashrate: p.hashrate,
                ratio: p.hashrate / free.hashrate.max(1e-9),
            });
        }
    }
    let report = BenchReport {
        miner: format!("z0-miner {}", env!("CARGO_PKG_VERSION")),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        duration_secs: args.duration,
        share_difficulty: opts.share_difficulty,
        results,
        prefix_cost,
        unavailable,
    };
    let json = serde_json::to_string_pretty(&report)?;
    if let Some(path) = &args.output {
        std::fs::write(path, &json)?;
    }
    if args.json {
        println!("{json}");
        return Ok(());
    }
    println!(
        "{:<6} {:<3} {:<44} {:<7} {:>14} {:>9} {:>7}",
        "engine", "dev", "device", "mode", "hashrate", "seconds", "shares"
    );
    for r in &report.results {
        let shares = if report.share_difficulty.is_some() {
            format!("{}/{}", r.shares_valid, r.shares_found)
        } else {
            "-".into()
        };
        let mode = if r.mode == Mode::Free {
            "free"
        } else {
            "prefix"
        };
        println!(
            "{:<6} {:<3} {:<44} {:<7} {:>14} {:>9.2} {:>7}",
            r.engine.as_str(),
            r.device_index,
            r.device,
            mode,
            r.hashrate_text,
            r.seconds,
            shares
        );
    }
    for c in &report.prefix_cost {
        println!(
            "{} device {}: z0 prefix / free nonce = {:.3}",
            c.engine.as_str(),
            c.device_index,
            c.ratio
        );
    }
    for (kind, why) in &report.unavailable {
        println!("{} not measured: {why}", kind.as_str());
    }
    Ok(())
}

fn devices(json: bool) -> anyhow::Result<()> {
    let report = engines::list_devices();
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    println!(
        "{:<6} {:<5} {:<8} {:<14} {:<8} name",
        "engine", "index", "backend", "type", "default"
    );
    for d in &report.devices {
        println!(
            "{:<6} {:<5} {:<8} {:<14} {:<8} {}  {}",
            d.engine.as_str(),
            d.index,
            d.backend,
            d.kind,
            if d.default { "yes" } else { "no" },
            d.name,
            d.detail
        );
    }
    for (kind, why) in &report.unavailable {
        println!("{} unavailable: {why}", kind.as_str());
    }
    println!("select with: --engine <engine> --devices <index>[,<index>...]");
    Ok(())
}

fn secret(value: &Option<String>, file: &Option<PathBuf>, what: &str) -> anyhow::Result<String> {
    match (value, file) {
        (Some(v), _) => Ok(v.trim().to_string()),
        (None, Some(f)) => Ok(std::fs::read_to_string(f)
            .map_err(|e| anyhow::anyhow!("{what}: cannot read {}: {e}", f.display()))?
            .trim()
            .to_string()),
        (None, None) => anyhow::bail!("{what} is required (see --help)"),
    }
}

fn mining_engines(args: &MineArgs) -> anyhow::Result<Vec<Built>> {
    let opts = args.engines.options();
    let choice = match args.engine {
        Some(c) => c,
        None if args.cuda_workers > 0 => EngineChoice::Only(EngineKind::Cuda),
        None if opts.cpu_workers.is_some() => EngineChoice::Only(EngineKind::Cpu),
        None => EngineChoice::Auto,
    };
    let mut built = vec![match choice {
        EngineChoice::Auto => engines::build_auto(&opts),
        EngineChoice::Only(kind) => engines::build(kind, &opts)?,
    }];
    // CPU threads next to a GPU engine only on request.
    if built[0].kind != EngineKind::Cpu {
        if let Some(n) = opts.cpu_workers {
            built.push(engines::build_cpu(n));
        }
    }
    Ok(built)
}

async fn resolve(pool: &str) -> anyhow::Result<SocketAddr> {
    if let Ok(a) = pool.parse() {
        return Ok(a);
    }
    tokio::net::lookup_host(pool)
        .await?
        .next()
        .ok_or_else(|| anyhow::anyhow!("pool address {pool} did not resolve"))
}

/// Where to mine and as whom: flags first, the rest from the pool's website.
struct Endpoint {
    pool: String,
    fingerprint: String,
    token: String,
    account: String,
    site: Option<String>,
    stratum: Option<url::Url>,
}

fn endpoint(args: &MineArgs) -> anyhow::Result<Endpoint> {
    use super::endpoint as ep;
    let route = args.pool.as_deref().or(args.pool_site.as_deref());
    let mut custom_site = None;
    let mut direct = None;
    if let Some(raw) = route {
        anyhow::ensure!(
            !raw.is_empty()
                && !raw.contains(['@', '?', '#', '\\'])
                && !raw.chars().any(char::is_whitespace),
            "invalid pool endpoint; use separate credentials"
        );
        let value = if raw.contains("://") {
            raw.to_owned()
        } else {
            format!("quic://{raw}")
        };
        let url = url::Url::parse(&value).map_err(|_| anyhow::anyhow!("invalid pool endpoint"))?;
        anyhow::ensure!(
            url.has_host() && url.username().is_empty() && url.password().is_none(),
            "invalid pool host"
        );
        match url.scheme() {
            "https" | "http" => {
                if url.scheme() == "http" {
                    let loopback = match url.host() {
                        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                        Some(url::Host::Domain("localhost")) => true,
                        _ => false,
                    };
                    anyhow::ensure!(
                        args.network == ep::Network::Dev && loopback,
                        "pool discovery and wallet registration require HTTPS except on a loopback devnet"
                    );
                }
                custom_site = Some(url.as_str().trim_end_matches('/').to_owned());
            }
            "stratum+tcp" | "stratum+ssl" | "quic" => {
                anyhow::ensure!(
                    args.pool_site.is_none()
                        && url.port().is_some_and(|p| p > 0)
                        && matches!(url.path(), "" | "/"),
                    "direct pool requires a host and explicit port"
                );
                if url.scheme() != "quic" {
                    let account = args
                        .account
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| anyhow::anyhow!("Stratum requires a pool-issued account"))?;
                    anyhow::ensure!(
                        args.token.is_none()
                            && args.token_file.is_none()
                            && args.pool_cert_sha256.is_none()
                            && args.pool_cert_sha256_file.is_none(),
                        "QUIC credentials do not apply to Stratum"
                    );
                    return Ok(Endpoint {
                        pool: format!("{}:{}", url.host().unwrap(), url.port().unwrap()),
                        account: account.to_string(),
                        fingerprint: String::new(),
                        token: String::new(),
                        site: None,
                        stratum: Some(url),
                    });
                }
                direct = Some(format!("{}:{}", url.host().unwrap(), url.port().unwrap()));
            }
            _ => anyhow::bail!("unsupported pool transport"),
        }
    }
    anyhow::ensure!(
        args.password.is_none(),
        "pool password applies to Stratum only"
    );
    if direct.is_some() {
        anyhow::ensure!(
            args.account.is_some()
                && (args.pool_cert_sha256.is_some() || args.pool_cert_sha256_file.is_some())
                && (args.token.is_some() || args.token_file.is_some()),
            "direct QUIC requires --account, an operator certificate pin, and an operator token"
        );
    }
    let given = |v: &Option<String>, f: &Option<PathBuf>, what: &str| {
        if v.is_some() || f.is_some() {
            secret(v, f, what).map(Some)
        } else {
            Ok(None)
        }
    };
    let mut fingerprint = given(
        &args.pool_cert_sha256,
        &args.pool_cert_sha256_file,
        "--pool-cert-sha256-file",
    )?;
    let mut token = given(&args.token, &args.token_file, "--token-file")?;
    if token.is_none()
        && direct.is_none()
        && (custom_site.is_none() || custom_site.as_deref() == Some("https://pool.z0.network"))
    {
        token = std::env::var("Z0_POOL_TOKEN").ok();
    }
    let mut pool = direct;
    let site = if pool.is_none() {
        custom_site.clone().or_else(|| args.network.pool_site())
    } else {
        None
    };
    if args.account.is_none() && args.address.is_none() {
        anyhow::bail!(
            "give your z0 payout address: z0-miner --address <your {} address>{}\n(or --account <worker-id>.<rig> if you registered on the pool's website)",
            args.network.address_prefix(),
            site.as_deref().map(|s| format!("\nThe pool is {s}; it pays that address in Z0.")).unwrap_or_default()
        );
    }
    if let Some(a) = &args.address {
        ep::check_address(args.network, a)?;
    }
    if pool.is_none() || fingerprint.is_none() || token.is_none() {
        let s = site.as_deref().ok_or_else(|| anyhow::anyhow!("{} has no default pool: give --pool-site, or --pool, --pool-cert-sha256 and --token", args.network.name()))?;
        match ep::fetch_lane(s, "qpow") {
            Ok(lane) => {
                if !lane.network.is_empty() && lane.network != args.network.name() {
                    anyhow::bail!(
                        "{s} runs {}, not {} (pass --network)",
                        lane.network,
                        args.network.name()
                    );
                }
                if custom_site.is_some() {
                    if let Some(pin) = fingerprint.as_ref() {
                        anyhow::ensure!(
                            lane.cert_sha256
                                .as_ref()
                                .is_some_and(|published| published.eq_ignore_ascii_case(pin)),
                            "discovery certificate pin differs from supplied pin"
                        );
                    }
                    if let Some(supplied) = token.as_ref() {
                        anyhow::ensure!(
                            lane.token.as_ref() == Some(supplied),
                            "discovery token differs from supplied token"
                        );
                    }
                }
                pool = pool.or(Some(lane.address()));
                fingerprint = fingerprint.or(lane.cert_sha256);
                token = token.or(lane.token);
            }
            Err(e) => {
                if custom_site.is_some() {
                    return Err(e);
                }
                log::warn!("pool website {s}: {e}");
                pool = pool.or_else(|| args.network.fallback_lane("qpow"));
            }
        }
    }
    let fingerprint = fingerprint.ok_or_else(|| anyhow::anyhow!("the pool certificate pin is unknown: pass --pool-cert-sha256 (shown on the pool's start page)"))?;
    let token = token.ok_or_else(|| {
        anyhow::anyhow!("the pool token is unknown: pass --token (shown on the pool's start page)")
    })?;
    let pool = pool.ok_or_else(|| anyhow::anyhow!("no pool address: pass --pool host:port"))?;
    let account = match (&args.account, &args.address) {
        (Some(a), _) => a.clone(),
        (None, Some(addr)) => {
            let s = site.as_deref().ok_or_else(|| {
                anyhow::anyhow!("registering --address needs the pool website: pass --pool-site")
            })?;
            ep::username(&ep::register(s, addr)?, &args.rig)
        }
        (None, None) => unreachable!("checked above"),
    };
    Ok(Endpoint {
        pool,
        fingerprint,
        token,
        account,
        site,
        stratum: None,
    })
}

struct FeeLogin {
    account: String,
    quic: Option<(String, String)>,
}

fn fee_credentials(
    lane: super::endpoint::Lane,
    pool: &str,
    expected_pin: &str,
) -> anyhow::Result<(String, String)> {
    anyhow::ensure!(
        lane.network == "z0-main" && lane.address().eq_ignore_ascii_case(pool),
        "developer discovery points to a different network or pool endpoint"
    );
    let pin = lane
        .cert_sha256
        .filter(|s| !s.is_empty() && s.eq_ignore_ascii_case(expected_pin))
        .ok_or_else(|| {
            anyhow::anyhow!("developer discovery certificate differs from the selected pool")
        })?;
    let token = lane
        .token
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("missing pool lane token"))?;
    Ok((pin, token))
}

fn stratum_registration(url: &url::Url) -> anyhow::Result<&'static str> {
    anyhow::ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && matches!(url.path(), "" | "/")
            && url.query().is_none()
            && url.fragment().is_none(),
        "unexpected Stratum route parameters"
    );
    match (url.host_str(), url.port(), url.scheme()) {
        (
            Some(
                "z0.rabidmining.com"
                | "na-east-z0.rabidmining.com"
                | "na-west-z0.rabidmining.com"
                | "eu-z0.rabidmining.com"
                | "asia-z0.rabidmining.com",
            ),
            Some(23335),
            "stratum+tcp",
        ) => Ok("https://pool.rabidmining.com/api/pool/z0"),
        (Some("stratum.miners.science"), Some(8845), "stratum+tcp" | "stratum+ssl") => {
            Ok("https://miners.science/z0/api")
        }
        (Some("stratum.miners.science"), Some(8835), "stratum+tcp" | "stratum+ssl") => {
            Ok("https://miners.science/z0/solo/api")
        }
        _ => anyhow::bail!("no verified developer registration for this Stratum route"),
    }
}

fn fee_login(
    site: Option<&str>,
    stratum: Option<&url::Url>,
    pool: &str,
    pin: &str,
    user: &str,
) -> anyhow::Result<FeeLogin> {
    use super::endpoint as ep;
    use sha2::{Digest, Sha256};
    let payout = fee::ADDRESS.trim();
    let (id, quic) = if let Some(url) = stratum {
        (
            ep::registered_payout(stratum_registration(url)?, payout)?,
            None,
        )
    } else {
        let site = site.ok_or_else(|| {
            anyhow::anyhow!("direct QUIC endpoint has no verified registration site")
        })?;
        let url = url::Url::parse(site)?;
        anyhow::ensure!(
            url.scheme() == "https",
            "developer registration requires HTTPS"
        );
        // Aria publishes per-worker solo discovery. Resolve the developer's own
        // worker at the operator root and construct its solo path independently.
        let (id, discovery) = if url.origin().ascii_serialization() == "https://z0.ariabrain.com"
            && url.path().strip_prefix("/solo/").is_some_and(|worker| {
                !worker.is_empty() && worker.bytes().all(|c| c.is_ascii_alphanumeric())
            }) {
            let id = ep::registered_payout("https://z0.ariabrain.com/api", payout)?;
            let discovery = format!("https://z0.ariabrain.com/solo/{id}");
            (id, discovery)
        } else {
            anyhow::ensure!(
                matches!(url.path().trim_matches('/'), "" | "z0" | "solo" | "z0/solo"),
                "no verified developer discovery for this pool path"
            );
            (
                ep::registered_payout(&format!("{site}/api"), payout)?,
                site.to_owned(),
            )
        };
        let credentials = fee_credentials(ep::fetch_lane(&discovery, "qpow")?, pool, pin)?;
        (id, Some(credentials))
    };
    let hash = hex::encode(Sha256::digest(user.as_bytes()));
    let account = ep::username(&id, &format!("mmfee-{}", &hash[..12]));
    anyhow::ensure!(account != user, "user and developer logins collide");
    Ok(FeeLogin { account, quic })
}

fn mine(mut args: MineArgs) -> anyhow::Result<()> {
    // The legacy environment address belongs to the default official pool.
    if args.address.is_none()
        && args.account.is_none()
        && args.pool.is_none()
        && args.pool_site.is_none()
    {
        args.address = std::env::var("Z0_ADDRESS").ok();
    }
    if args.no_color {
        std::env::set_var("Z0_COLOR", "mono");
    }
    if let Some(cost) = args.electricity_cost {
        // Clap resolves explicit CLI values ahead of the compatible environment setting.
        std::env::set_var("Z0_ELECTRICITY_COST_PER_KWH", cost.to_string());
    }
    std::env::set_var("CUDA_DEVICE_ORDER", "PCI_BUS_ID");
    let Endpoint {
        pool,
        fingerprint,
        token,
        account,
        site,
        stratum,
    } = endpoint(&args)?;
    let mainnet = args.network == super::endpoint::Network::Main;
    let official = mainnet && site.as_deref() == Some("https://pool.z0.network");
    if official {
        anyhow::ensure!(
            pool == "mine.z0.network:7777",
            "use the official QPoW endpoint"
        );
    }
    eprintln!(
        "MeGaMiNeR {} | QPoW | {} | {pool}",
        env!("CARGO_PKG_VERSION"),
        if mainnet {
            "2% developer active mining time"
        } else {
            "non-mainnet fee inactive"
        }
    );
    let banner_written = super::banner::write(
        &mut std::io::stderr().lock(),
        super::banner::terminal_columns(),
        args.no_banner,
        args.no_color,
    )
    .is_ok();
    let dashboard_at = (!args.no_banner && banner_written && std::io::stderr().is_terminal())
        .then(|| Instant::now() + Duration::from_secs(30));
    // Engines start before the async runtime: GPU initialisation blocks.
    let built = mining_engines(&args)?;
    let mut threads: Vec<Arc<dyn MinerEngine>> = Vec::new();
    for b in &built {
        if b.devices.is_empty() {
            log::info!("engine {}: {} worker thread(s)", b.kind.as_str(), b.workers);
        } else {
            log::info!(
                "engine {}: {} (batch {} nonces)",
                b.kind.as_str(),
                b.devices.join(", "),
                b.batch
            );
        }
        threads.extend((0..b.workers).map(|_| b.engine.clone()));
    }
    anyhow::ensure!(!threads.is_empty(), "no workers");

    let cuda_count = built
        .iter()
        .filter(|b| b.kind == EngineKind::Cuda)
        .map(|b| b.workers)
        .sum::<usize>();
    let device_pci = built
        .iter()
        .find(|engine| engine.kind == EngineKind::Cuda)
        .map(|engine| engine.device_pci.clone())
        .unwrap_or_default();
    let mut counters = MinerStats::default();
    counters
        .hive_hashes
        .resize_with(cuda_count, Default::default);
    let stats = Arc::new(counters);
    monitor::init(
        &pool,
        &account,
        cuda_count,
        built
            .iter()
            .map(|b| b.kind.as_str())
            .collect::<Vec<_>>()
            .join("+"),
        mainnet,
        official,
    );
    ui::start(dashboard_at);
    monitor::logger();
    log::info!(
        "MeGaMiNeR {} QPoW {pool} | {}",
        env!("CARGO_PKG_VERSION"),
        if mainnet {
            "2% developer mining time"
        } else {
            "fee inactive"
        }
    );
    telemetry::start(stats.clone(), device_pci);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let mut workers = super::Workers::spawn(threads, stats.clone());
        if mainnet {
            let state_key = if official {
                account.clone()
            } else {
                format!(
                    "{}\0{}\0{}",
                    site.as_deref().unwrap_or("direct"),
                    pool,
                    account
                )
            };
            workers.fee = fee::Schedule::new(&state_key)?;
        }
        let lookup = || {
            let (site, url, pool, pin, user) = (
                site.clone(),
                stratum.clone(),
                pool.clone(),
                fingerprint.clone(),
                account.clone(),
            );
            tokio::task::spawn_blocking(move || {
                fee_login(site.as_deref(), url.as_ref(), &pool, &pin, &user)
            })
        };
        let mut registration = mainnet.then(lookup);
        let mut login: Option<FeeLogin> = None;
        loop {
            workers.fee.begin();
            let is_dev = workers.fee.dev;
            if is_dev && login.is_none() {
                if registration.as_ref().is_some_and(|job| job.is_finished()) {
                    match registration.take().unwrap().await? {
                        Ok(registered) => login = Some(registered),
                        Err(e) => {
                            log::warn!("Developer payout mapping unavailable on selected pool: {e}")
                        }
                    }
                }
                if login.is_none() {
                    if registration.is_none() {
                        registration = Some(lookup());
                    }
                    workers.fee.failed();
                    continue;
                }
            }
            let developer = login.as_ref().filter(|_| is_dev);
            let current = developer.map_or(account.as_str(), |d| d.account.as_str());
            let session_pool = &pool;
            let (session_pin, session_token) = developer
                .and_then(|d| d.quic.as_ref())
                .map_or((&fingerprint, &token), |(p, t)| (p, t));
            log::info!(
                "{} session connecting {session_pool}",
                if is_dev { "DEVELOPER 2%" } else { "USER 98%" }
            );
            let result = if let Some(url) = stratum.as_ref() {
                super::run_route(
                    &mut workers,
                    super::Route::Stratum(
                        url,
                        if is_dev {
                            "x"
                        } else {
                            args.password.as_deref().unwrap_or("")
                        },
                    ),
                    current,
                    stats.clone(),
                )
                .await
            } else {
                match resolve(session_pool).await {
                    Ok(addr) => {
                        super::run_with(
                            &mut workers,
                            addr,
                            session_pin,
                            session_token,
                            current,
                            stats.clone(),
                        )
                        .await
                    }
                    Err(e) => Err(e),
                }
            };
            if let Err(e) = &result {
                if e.is::<super::NoWorkers>()
                    || e.chain()
                        .filter_map(|x| x.downcast_ref::<std::io::Error>())
                        .any(|x| x.raw_os_error() == Some(24))
                {
                    return result;
                }
            }
            if workers.fee.changed {
                log::info!("Session complete, switching accounts");
                continue;
            }
            if is_dev {
                log::warn!(
                    "Developer connection interrupted: {result:?}. Restoring user immediately"
                );
                login = None;
                registration = Some(lookup());
                workers.fee.failed();
                continue;
            }
            let err = result
                .err()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "connection closed".into());
            if args.reconnect_secs == 0 {
                anyhow::bail!("pool connection ended: {err}");
            }
            log::warn!(
                "pool connection ended: {err}; retrying in {}s",
                args.reconnect_secs
            );
            tokio::time::sleep(Duration::from_secs(args.reconnect_secs)).await;
        }
    })
}

#[cfg(feature = "cuda")]
fn cuda_selftest() -> anyhow::Result<()> {
    use primitive_types::U512;
    let engine =
        engine_cuda::CudaEngine::try_new(256, 0).map_err(|err| anyhow::anyhow!("{err}"))?;
    for (index, pci) in engine.device_pci_bus_ids().iter().enumerate() {
        for (i, vector) in pow_core::NONCE_HASH_KVS.iter().enumerate() {
            let mut header = [0; 32];
            hex::decode_to_slice(vector.header.trim_start_matches("0x"), &mut header)?;
            let start = U512::from_big_endian(&hex::decode(vector.nonce.trim_start_matches("0x"))?);
            let expected =
                U512::from_big_endian(&hex::decode(vector.hash.trim_start_matches("0x"))?);
            let ctx = engine.prepare_context(header, U512::one());
            let values = engine
                .hash_nonces_on_device(index, header, start, 1)
                .map_err(|err| anyhow::anyhow!("GPU {index} ({pci}): {err}"))?;
            anyhow::ensure!(
                values.as_slice() == [expected]
                    && expected == pow_core::hash_from_nonce(&ctx, start),
                "GPU {index} ({pci}) or CPU mismatch on vector {i}"
            );
        }
        println!(
            "GPU {index} ({pci}): {} CUDA/CPU reference vectors passed",
            pow_core::NONCE_HASH_KVS.len()
        );
    }
    Ok(())
}

/// Entry point of the `z0-miner` binary.
pub fn main() -> anyhow::Result<()> {
    // The upstream engines log every search call at info level; keep them to warnings unless
    // RUST_LOG says otherwise.
    let cli = Cli::parse();
    if cli.command.is_some() {
        env_logger::Builder::from_env(
            env_logger::Env::default().default_filter_or("info,cuda_engine=warn,gpu_engine=warn"),
        )
        .init();
    }
    match cli.command {
        Some(Command::Devices { json }) => devices(json),
        Some(Command::Benchmark(args)) => benchmark(args),
        #[cfg(feature = "cuda")]
        Some(Command::Selftest) => cuda_selftest(),
        None => mine(cli.mine),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_and_new_command_lines_parse() {
        // The dev service's command line (before --engine existed).
        let c = Cli::try_parse_from([
            "z0-miner",
            "--pool-cert-sha256-file",
            "c",
            "--token-file",
            "t",
            "--account",
            "a",
            "--cpu-workers",
            "1",
        ])
        .unwrap();
        assert!(
            c.command.is_none() && c.mine.engine.is_none() && c.mine.engines.cpu_workers == Some(1)
        );
        let c = Cli::try_parse_from([
            "z0-miner",
            "--pool-cert-sha256-file",
            "c",
            "--token-file",
            "t",
            "--cuda-workers",
            "1",
            "--cuda-batch",
            "4194304",
        ])
        .unwrap();
        assert_eq!(
            (c.mine.cuda_workers, c.mine.engines.gpu_batch),
            (1, Some(4194304))
        );
        let c = Cli::try_parse_from([
            "z0-miner",
            "--pool",
            "pool.example:9933",
            "--pool-cert-sha256",
            "ab",
            "--token",
            "t",
            "--engine",
            "wgpu",
            "--devices",
            "0,2",
        ])
        .unwrap();
        assert_eq!(c.mine.engine, Some(EngineChoice::Only(EngineKind::Wgpu)));
        assert_eq!(c.mine.engines.devices, Some(vec![0, 2]));
        let c = Cli::try_parse_from([
            "z0-miner",
            "benchmark",
            "--engine",
            "cpu,wgpu",
            "--duration",
            "3",
            "--json",
        ])
        .unwrap();
        assert!(
            matches!(c.command, Some(Command::Benchmark(ref b)) if b.json && b.engine == "cpu,wgpu")
        );
        assert!(matches!(
            Cli::try_parse_from(["z0-miner", "devices"])
                .unwrap()
                .command,
            Some(Command::Devices { json: false })
        ));
        assert!(Cli::try_parse_from(["z0-miner", "--engine", "opencl"]).is_err());
        let c = Cli::try_parse_from([
            "z0-miner",
            "--no-banner",
            "--no-color",
            "--address",
            "z01fixture",
        ])
        .unwrap();
        assert!(c.mine.no_banner && c.mine.no_color);
    }

    #[test]
    fn electricity_cost_argument_validates_and_parses() {
        assert_eq!(parse_electricity_cost("0").unwrap(), 0.0);
        assert_eq!(parse_electricity_cost("0.08").unwrap(), 0.08);
        assert_eq!(parse_electricity_cost("1000").unwrap(), 1000.0);
        for invalid in ["-0.01", "NaN", "inf", "1e999", "1000.01", "eight"] {
            assert!(parse_electricity_cost(invalid).is_err(), "{invalid}");
        }

        let cli = Cli::try_parse_from([
            "z0-miner",
            "--account",
            "worker.rig",
            "--electricity-cost",
            "0.08",
        ])
        .unwrap();
        assert_eq!(cli.mine.electricity_cost, Some(0.08));
    }

    #[test]
    fn external_fee_never_uses_partial_or_foreign_credentials() {
        let lane = super::super::endpoint::Lane {
            host: "mine.z0.network".into(),
            port: 7777,
            cert_sha256: Some("fee-pin".into()),
            token: Some("fee-token".into()),
            network: "z0-main".into(),
        };
        assert_eq!(
            fee_credentials(lane.clone(), "mine.z0.network:7777", "fee-pin").unwrap(),
            ("fee-pin".into(), "fee-token".into())
        );
        for invalid in [
            super::super::endpoint::Lane {
                token: None,
                ..lane.clone()
            },
            super::super::endpoint::Lane {
                cert_sha256: None,
                ..lane.clone()
            },
            super::super::endpoint::Lane {
                host: "user-pool.invalid".into(),
                ..lane.clone()
            },
            super::super::endpoint::Lane {
                network: "z0-test".into(),
                ..lane
            },
        ] {
            assert!(fee_credentials(invalid, "mine.z0.network:7777", "fee-pin").is_err());
        }
    }

    #[test]
    fn developer_stratum_registration_is_bound_to_transport_host_and_port() {
        for other in [
            "stratum+ssl://z0.rabidmining.com:23335",
            "stratum+tcp://z0.rabidmining.com:23336",
            "stratum+tcp://another.invalid:23335",
            "stratum+tcp://eu-z0.rabidmining.com.invalid:23335",
            "stratum+tcp://eu-z0.rabidmining.com:23335/solo",
            "stratum+tcp://eu-z0.rabidmining.com:23335/?mode=solo",
            "stratum+tcp://account@eu-z0.rabidmining.com:23335",
        ] {
            assert!(stratum_registration(&url::Url::parse(other).unwrap()).is_err());
        }
        for host in ["z0", "na-east-z0", "na-west-z0", "eu-z0", "asia-z0"] {
            let route =
                url::Url::parse(&format!("stratum+tcp://{host}.rabidmining.com:23335")).unwrap();
            assert_eq!(
                stratum_registration(&route).unwrap(),
                "https://pool.rabidmining.com/api/pool/z0"
            );
        }
        for scheme in ["stratum+tcp", "stratum+ssl"] {
            for (port, api) in [
                (8845, "https://miners.science/z0/api"),
                (8835, "https://miners.science/z0/solo/api"),
            ] {
                let route =
                    url::Url::parse(&format!("{scheme}://stratum.miners.science:{port}")).unwrap();
                assert_eq!(stratum_registration(&route).unwrap(), api);
            }
        }
        assert!(fee_login(None, None, "other.invalid:7777", "pin", "user").is_err());
        assert!(fee_login(
            Some("https://other.invalid/solo/user123"),
            None,
            "other.invalid:7777",
            "pin",
            "user"
        )
        .is_err());
    }

    #[test]
    fn custom_pool_routes_fail_closed_before_official_discovery() {
        for transport in ["stratum+tcp", "stratum+ssl"] {
            let addr = format!("{transport}://gpu.example.invalid:23335");
            let cli = Cli::try_parse_from([
                "z0-miner",
                "--url",
                &addr,
                "--user",
                "external.rig",
                "--pass",
                "private-fixture",
            ])
            .unwrap();
            let ep = endpoint(&cli.mine).unwrap();
            assert_eq!(ep.stratum.unwrap().scheme(), transport);
            assert!(ep.site.is_none() && ep.token.is_empty());
            assert_eq!(ep.account, "external.rig");
        }
        for raw in [
            "unverified://example.invalid:123",
            "quic://leak@example.invalid:1",
            "stratum+tcp://example.invalid",
        ] {
            let cli = Cli::try_parse_from(["z0-miner", "--pool", raw, "--account", "external.rig"])
                .unwrap();
            assert!(endpoint(&cli.mine).is_err());
        }
        let cli = Cli::try_parse_from([
            "z0-miner",
            "--pool",
            "example.invalid:7777",
            "--account",
            "external.rig",
        ])
        .unwrap();
        assert!(endpoint(&cli.mine)
            .err()
            .unwrap()
            .to_string()
            .contains("operator token"));
    }

    #[test]
    fn plaintext_pool_sites_are_rejected_before_discovery_or_registration() {
        for (network, site) in [
            ("main", "http://127.0.0.1:1"),
            ("main", "http://example.invalid"),
            ("test", "http://[::1]:1"),
            ("dev", "http://localhost.example.invalid"),
        ] {
            let cli = Cli::try_parse_from([
                "z0-miner",
                "--network",
                network,
                "--pool-site",
                site,
                "--address",
                "fixture",
            ])
            .unwrap();
            assert!(endpoint(&cli.mine)
                .err()
                .unwrap()
                .to_string()
                .contains("require HTTPS"));
        }
    }

    #[test]
    fn independent_discovery_preserves_solo_path_and_uses_its_own_credentials() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}/solo/fixture/", listener.local_addr().unwrap());
        let serve = std::thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let request = BufReader::new(&conn).lines().next().unwrap().unwrap();
            assert_eq!(request, "GET /solo/fixture/api/config HTTP/1.1");
            let body = r#"{"pool":{"network":"z0-dev"},"lanes":[{"algo":"qpow","host":"example.invalid","port":7777,"token":"fixture-token","cert_sha256":"ab"}]}"#;
            write!(
                conn,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let cli = Cli::try_parse_from([
            "z0-miner",
            "--network",
            "dev",
            "--pool",
            &site,
            "--user",
            "issued.Z0V4",
        ])
        .unwrap();
        let e = endpoint(&cli.mine).unwrap();
        serve.join().unwrap();
        assert_eq!(e.account, "issued.Z0V4");
        assert_eq!(e.pool, "example.invalid:7777");
        assert_eq!(e.token, "fixture-token");
        assert_eq!(e.site.as_deref(), Some(site.trim_end_matches('/')));
    }

    #[test]
    fn mainnet_defaults_and_first_run() {
        use crate::miner::endpoint::Network;
        // Out of the box: mainnet, the pool website decides the lane.
        let c = Cli::try_parse_from(["z0-miner", "--address", "z01abc"]).unwrap();
        assert_eq!(
            (c.mine.network, c.mine.pool.as_deref(), c.mine.rig.as_str()),
            (Network::Main, None, "rig1")
        );
        assert!(
            Cli::try_parse_from(["z0-miner", "--address", "z01abc", "--account", "w.r"]).is_err()
        );
        // No payout address and no account: a clear message, nothing contacted.
        let c = Cli::try_parse_from(["z0-miner"]).unwrap();
        let e = endpoint(&c.mine).err().unwrap().to_string();
        assert!(
            e.contains("--address") && e.contains("z01") && e.contains("pool.z0.network"),
            "{e}"
        );
        // An address of another network is refused before any request.
        let c = Cli::try_parse_from(["z0-miner", "--address", "z0dev1abc"]).unwrap();
        assert!(endpoint(&c.mine).is_err());
        // Everything given: no website needed (the lab and operator command lines).
        let c = Cli::try_parse_from([
            "z0-miner",
            "--pool",
            "127.0.0.1:9933",
            "--pool-cert-sha256",
            "ab",
            "--token",
            "t",
            "--account",
            "w.cpu",
        ])
        .unwrap();
        let e = endpoint(&c.mine).unwrap();
        assert_eq!(
            (
                e.pool.as_str(),
                e.fingerprint.as_str(),
                e.token.as_str(),
                e.account.as_str()
            ),
            ("127.0.0.1:9933", "ab", "t", "w.cpu")
        );
        // Test network: no public pool yet, so the flags are required.
        let c = Cli::try_parse_from(["z0-miner", "--network", "test", "--account", "w.r"]).unwrap();
        assert!(endpoint(&c.mine)
            .err()
            .unwrap()
            .to_string()
            .contains("no default pool"));
    }
}
