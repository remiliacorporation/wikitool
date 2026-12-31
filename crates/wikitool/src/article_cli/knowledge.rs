use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand, ValueEnum};
use serde::Serialize;
use serde_json::Value;
use wikitool_core::evidence::{
    RcaseEvidenceExport, build_evidence_registry, import_rcase_export, verify_evidence_registry,
};
use wikitool_core::filesystem::{
    relative_path_to_title, validate_project_path, validate_scoped_path,
};
use wikitool_core::knowledge::{KnowledgeBatch, build_exocore_batch, render_exocore_jsonl};
use wikitool_core::site::load_site_adapter;
use wikitool_core::support::{atomic_write, compute_sha256};

use crate::RuntimeOptions;
use crate::cli_support::{normalize_path, resolve_runtime_paths};

use super::selection::{
    ArticleTargetSelection, article_selection_from_args, resolve_article_targets,
};

#[derive(Debug, Args)]
pub(crate) struct ArticleKnowledgeArgs {
    #[command(subcommand)]
    command: ArticleKnowledgeSubcommand,
}

#[derive(Debug, Subcommand)]
enum ArticleKnowledgeSubcommand {
    #[command(about = "Emit an SDK-compatible Exocore JSONL evidence batch")]
    Export(ArticleKnowledgeExportArgs),
    #[command(about = "Run Parsley controlled-language checks on article prose")]
    Language(ArticleKnowledgeLanguageArgs),
    #[command(about = "Validate an Exocore evidence batch without writing to its store")]
    Check(ArticleKnowledgeCheckArgs),
    #[command(about = "Export a selected article set and write a hash-bound manifest")]
    Batch(ArticleKnowledgeBatchArgs),
    #[command(about = "Emit a portable evidence registry for article references")]
    Evidence(ArticleKnowledgeEvidenceArgs),
    #[command(about = "Verify local evidence records against their locators")]
    EvidenceVerify(ArticleKnowledgeEvidenceVerifyArgs),
    #[command(about = "Import a read-only portable rcase evidence export")]
    EvidenceImportRcase(ArticleKnowledgeEvidenceImportRcaseArgs),
    #[command(about = "Assemble a hash-bound article improvement packet")]
    Packet(ArticleKnowledgePacketArgs),
}

#[derive(Debug, Args)]
struct ArticleKnowledgeExportArgs {
    #[arg(value_name = "PATH", help = "Article or draft wikitext file")]
    path: PathBuf,
    #[arg(
        long,
        value_name = "TITLE",
        help = "Canonical article title for a draft outside wiki_content/"
    )]
    title: Option<String>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write the batch to this project-relative file instead of stdout"
    )]
    output: Option<PathBuf>,
    #[arg(
        long,
        value_name = "IDENTITY",
        default_value = "wikitool",
        help = "Provenance label stored in Exocore rows"
    )]
    asserted_by: String,
    #[arg(long, value_enum, default_value_t = KnowledgeOutputFormat::Jsonl, value_name = "FORMAT", help = "Output format: jsonl|json|text")]
    format: KnowledgeOutputFormat,
}

#[derive(Debug, Args)]
struct ArticleKnowledgeLanguageArgs {
    #[arg(value_name = "PATH", help = "Article or draft wikitext file")]
    path: PathBuf,
    #[arg(
        long,
        value_name = "TITLE",
        help = "Canonical article title for a draft outside wiki_content/"
    )]
    title: Option<String>,
    #[arg(
        long,
        value_name = "COMMAND",
        help = "Parsley executable; defaults to WIKITOOL_PARSLEY or parsley"
    )]
    command: Option<PathBuf>,
    #[arg(long = "command-arg", value_name = "ARG", help = "Additional argument passed to the Parsley executable", action = clap::ArgAction::Append)]
    command_args: Vec<String>,
    #[arg(
        long,
        default_value = "encyclopedic",
        value_name = "PROFILE",
        help = "Parsley profile"
    )]
    profile: String,
}

#[derive(Debug, Args)]
struct ArticleKnowledgeCheckArgs {
    #[arg(value_name = "PATH", help = "Article or draft wikitext file")]
    path: PathBuf,
    #[arg(
        long,
        value_name = "TITLE",
        help = "Canonical article title for a draft outside wiki_content/"
    )]
    title: Option<String>,
    #[arg(
        long,
        value_name = "COMMAND",
        help = "Exocore executable; defaults to WIKITOOL_EXOCORE or exocore"
    )]
    command: Option<PathBuf>,
    #[arg(
        long = "command-arg",
        value_name = "ARG",
        help = "Argument placed before the Exocore subcommand, useful for bun scripts",
        action = clap::ArgAction::Append
    )]
    command_args: Vec<String>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Existing Exocore vault to validate against; otherwise a temporary vault is initialized"
    )]
    root: Option<PathBuf>,
    #[arg(
        long,
        value_name = "IDENTITY",
        default_value = "wikitool",
        help = "Provenance label passed to Exocore"
    )]
    asserted_by: String,
}

#[derive(Debug, Args)]
struct ArticleKnowledgeBatchArgs {
    #[arg(value_name = "PATH", help = "One article path under wiki_content/")]
    path: Option<PathBuf>,
    #[arg(
        long = "title",
        value_name = "TITLE",
        help = "Select a local article title"
    )]
    titles: Vec<String>,
    #[arg(
        long = "path",
        value_name = "PATH",
        help = "Select an article path under wiki_content/"
    )]
    paths: Vec<PathBuf>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Read one canonical page title per line"
    )]
    titles_file: Option<PathBuf>,
    #[arg(long, help = "Export the current changed main-namespace article set")]
    changed: bool,
    #[arg(
        long,
        value_name = "PATH",
        default_value = ".wikitool/knowledge/batch.jsonl",
        help = "Project-relative combined Exocore JSONL output"
    )]
    output: PathBuf,
    #[arg(
        long,
        value_name = "PATH",
        default_value = ".wikitool/knowledge/manifest.json",
        help = "Project-relative batch manifest output"
    )]
    manifest: PathBuf,
    #[arg(
        long,
        value_name = "IDENTITY",
        default_value = "wikitool",
        help = "Provenance label stored in Exocore rows"
    )]
    asserted_by: String,
}

#[derive(Debug, Args)]
struct ArticleKnowledgeEvidenceArgs {
    #[arg(value_name = "PATH", help = "Article or draft wikitext file")]
    path: PathBuf,
    #[arg(
        long,
        value_name = "TITLE",
        help = "Canonical article title for a draft outside wiki_content/"
    )]
    title: Option<String>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write registry JSON to this project-relative file"
    )]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct ArticleKnowledgeEvidenceVerifyArgs {
    #[arg(value_name = "PATH", help = "Evidence registry JSON file")]
    registry: PathBuf,
    #[arg(
        long,
        value_name = "PATH",
        help = "Project root used to resolve file locators"
    )]
    root: Option<PathBuf>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write verification JSON to this project-relative file"
    )]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct ArticleKnowledgeEvidenceImportRcaseArgs {
    #[arg(value_name = "PATH", help = "Portable rcase evidence export JSON")]
    file: PathBuf,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write the imported registry JSON to this project-relative file"
    )]
    output: PathBuf,
}

#[derive(Debug, Args)]
struct ArticleKnowledgePacketArgs {
    #[arg(value_name = "PATH", help = "Article or draft wikitext file")]
    path: PathBuf,
    #[arg(long, value_name = "PATH", help = "Parsley language report JSON")]
    language_report: Option<PathBuf>,
    #[arg(long, value_name = "PATH", help = "Portable evidence registry JSON")]
    evidence: Option<PathBuf>,
    #[arg(long, value_name = "PATH", help = "Evidence verification report JSON")]
    evidence_verification: Option<PathBuf>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Exocore receipt or check report JSON"
    )]
    exocore: Option<PathBuf>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write packet JSON to this project-relative file"
    )]
    output: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum KnowledgeOutputFormat {
    Jsonl,
    Json,
    Text,
}

#[derive(Debug, Serialize)]
struct LanguageReport {
    schema: &'static str,
    title: String,
    relative_path: String,
    article_id: String,
    content_sha256: String,
    source_status: &'static str,
    command: Vec<String>,
    profile: String,
    process_status: Option<i32>,
    findings: Value,
}

#[derive(Debug, Serialize)]
struct KnowledgeCheckReport {
    schema: &'static str,
    title: String,
    relative_path: String,
    content_sha256: String,
    command: Vec<String>,
    root: String,
    receipt: Value,
}

#[derive(Debug, Serialize)]
struct KnowledgeBatchManifest {
    schema: &'static str,
    generated_at: String,
    project_root: String,
    adapter_id: String,
    asserted_by: String,
    selection: ArticleTargetSelection,
    output_path: String,
    receipts_dir: String,
    jsonl_sha256: String,
    target_count: usize,
    article_count: usize,
    item_count: usize,
    failure_count: usize,
    status: &'static str,
    articles: Vec<KnowledgeBatchArticle>,
    failures: Vec<KnowledgeBatchFailure>,
}

#[derive(Debug, Serialize)]
struct KnowledgeBatchArticle {
    title: String,
    relative_path: String,
    article_id: String,
    source_hash: String,
    item_count: usize,
    receipt_path: String,
}

#[derive(Debug, Serialize)]
struct KnowledgeArticleReceipt {
    schema: &'static str,
    status: &'static str,
    title: String,
    relative_path: String,
    article_id: String,
    source_hash: String,
    item_count: usize,
    adapter_id: String,
    asserted_by: String,
}

#[derive(Debug, Serialize)]
struct KnowledgeBatchFailure {
    relative_path: String,
    error: String,
}

pub(crate) fn run_article_knowledge(
    runtime: &RuntimeOptions,
    args: ArticleKnowledgeArgs,
) -> Result<()> {
    match args.command {
        ArticleKnowledgeSubcommand::Export(args) => run_export(runtime, args),
        ArticleKnowledgeSubcommand::Language(args) => run_language(runtime, args),
        ArticleKnowledgeSubcommand::Check(args) => run_check(runtime, args),
        ArticleKnowledgeSubcommand::Batch(args) => run_batch(runtime, args),
        ArticleKnowledgeSubcommand::Evidence(args) => run_evidence(runtime, args),
        ArticleKnowledgeSubcommand::EvidenceVerify(args) => run_evidence_verify(runtime, args),
        ArticleKnowledgeSubcommand::EvidenceImportRcase(args) => {
            run_evidence_import_rcase(runtime, args)
        }
        ArticleKnowledgeSubcommand::Packet(args) => run_packet(runtime, args),
    }
}

fn run_export(runtime: &RuntimeOptions, args: ArticleKnowledgeExportArgs) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let input = resolve_input(&paths, &args.path)?;
    let wikitext = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let title = resolve_title(&paths, &input, args.title.as_deref())?;
    let relative_path = input
        .strip_prefix(&paths.project_root)
        .map(normalize_path)
        .unwrap_or_else(|_| normalize_path(&input));
    let adapter = load_site_adapter(&paths)?;
    let batch = build_exocore_batch(
        &title,
        &relative_path,
        &wikitext,
        &args.asserted_by,
        &adapter.adapter_id,
    );
    let output = match args.format {
        KnowledgeOutputFormat::Jsonl => render_exocore_jsonl(&batch),
        KnowledgeOutputFormat::Json => serde_json::to_string_pretty(&batch)? + "\n",
        KnowledgeOutputFormat::Text => format_text_batch(&batch),
    };
    if let Some(path) = args.output {
        let destination = resolve_project_output(&paths, &path)?;
        atomic_write(&destination, output.as_bytes())?;
        println!(
            "knowledge export: {} ({}, {} item(s), sha256={})",
            normalize_path(&destination),
            args.format.as_str(),
            batch.items.len(),
            batch.source_hash
        );
    } else {
        print!("{output}");
    }
    Ok(())
}

fn run_language(runtime: &RuntimeOptions, args: ArticleKnowledgeLanguageArgs) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let input = resolve_input(&paths, &args.path)?;
    let wikitext = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let title = resolve_title(&paths, &input, args.title.as_deref())?;
    let relative_path = input
        .strip_prefix(&paths.project_root)
        .map(normalize_path)
        .unwrap_or_else(|_| normalize_path(&input));
    let content_sha256 = compute_sha256(&wikitext);
    let article_id = format!("wikitool:article:{content_sha256}");
    let source_status = if relative_path.starts_with("drafts/") {
        "draft"
    } else {
        "unknown"
    };
    let plain = wikitool_core::knowledge::plain_article_text(&wikitext);
    if plain.trim().is_empty() {
        bail!("article contains no prose after MediaWiki markup was removed");
    }
    let items = plain
        .split("\n\n")
        .filter(|paragraph| !paragraph.trim().is_empty())
        .enumerate()
        .map(|(index, paragraph)| {
            serde_json::json!({
                "id": format!("{title}#p{}", index + 1),
                "article_id": article_id,
                "source_hash": content_sha256,
                "source_status": source_status,
                "text": paragraph,
                "profile": args.profile,
                "sourced": false,
                "lead": index == 0,
            })
        })
        .collect::<Vec<_>>();
    let item_ids = items
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .collect::<std::collections::HashSet<_>>();
    let input_json = serde_json::to_vec(&items)?;
    let executable = args
        .command
        .or_else(|| env::var_os("WIKITOOL_PARSLEY").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("parsley"));
    let parsley_args = vec![
        "--stdin".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--profile".to_string(),
        args.profile.clone(),
    ];
    let mut command = Command::new(&executable);
    command
        .args(&args.command_args)
        .args(&parsley_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().with_context(|| {
        format!(
            "failed to start Parsley command {}; set --command or WIKITOOL_PARSLEY",
            normalize_path(&executable)
        )
    })?;
    child
        .stdin
        .take()
        .context("Parsley stdin was not available")?
        .write_all(&input_json)
        .context("failed to send article prose to Parsley")?;
    let output = child
        .wait_with_output()
        .context("failed to wait for Parsley")?;
    if output.status.code() == Some(2) {
        bail!(
            "Parsley could not run: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let findings: Value = serde_json::from_slice(&output.stdout).with_context(|| {
        format!(
            "Parsley returned non-JSON output: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
    })?;
    validate_parsley_output(&findings, &item_ids)?;
    let report = LanguageReport {
        schema: "wikitool.article-language-report@1",
        title,
        relative_path,
        article_id,
        content_sha256,
        source_status,
        command: std::iter::once(normalize_path(&executable))
            .chain(args.command_args)
            .chain(parsley_args)
            .collect(),
        profile: args.profile,
        process_status: output.status.code(),
        findings,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn validate_parsley_output(
    output: &Value,
    item_ids: &std::collections::HashSet<&str>,
) -> Result<()> {
    let findings = output
        .get("findings")
        .and_then(Value::as_array)
        .context("Parsley JSON output is missing a findings array")?;
    if let Some(not_built) = output.get("not_built")
        && !not_built.is_object()
    {
        bail!("Parsley JSON output not_built must be an object");
    }
    for (index, finding) in findings.iter().enumerate() {
        let finding = finding
            .as_object()
            .with_context(|| format!("Parsley finding {index} must be a JSON object"))?;
        if let Some(id) = finding.get("id") {
            let id = id
                .as_str()
                .with_context(|| format!("Parsley finding {index} id must be a string"))?;
            if !item_ids.contains(id) {
                bail!("Parsley finding {index} refers to unknown article paragraph {id:?}");
            }
        }
    }
    Ok(())
}

fn run_check(runtime: &RuntimeOptions, args: ArticleKnowledgeCheckArgs) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let input = resolve_input(&paths, &args.path)?;
    let wikitext = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let title = resolve_title(&paths, &input, args.title.as_deref())?;
    let relative_path = input
        .strip_prefix(&paths.project_root)
        .map(normalize_path)
        .unwrap_or_else(|_| normalize_path(&input));
    let adapter = load_site_adapter(&paths)?;
    let batch = build_exocore_batch(
        &title,
        &relative_path,
        &wikitext,
        &args.asserted_by,
        &adapter.adapter_id,
    );
    let executable = args
        .command
        .or_else(|| env::var_os("WIKITOOL_EXOCORE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("exocore"));
    let command_prefix = args.command_args.clone();
    let capabilities = run_exocore_command(
        &executable,
        &command_prefix,
        ["capabilities", "--json"],
        None,
    )
    .with_context(|| "failed to query Exocore capabilities before validation")?;
    if !capabilities.status.success() {
        bail!(
            "Exocore capability probe failed: {}. Use an SDK Exocore CLI that supports capabilities --json",
            command_failure_text(&capabilities.stderr, &capabilities.stdout),
        );
    }
    let capabilities_json: Value =
        serde_json::from_slice(&capabilities.stdout).with_context(|| {
            format!(
                "Exocore capability probe returned non-JSON output: {}",
                command_failure_text(&capabilities.stderr, &capabilities.stdout)
            )
        })?;
    validate_exocore_capabilities(&capabilities_json)?;
    let (root, temporary_root) = match args.root {
        Some(root) => (root, false),
        None => (temporary_exocore_root(&batch.source_hash)?, true),
    };
    if temporary_root {
        let init = match run_exocore_command(
            &executable,
            &command_prefix,
            ["init", "--root", normalize_path(&root).as_str()],
            None,
        ) {
            Ok(output) => output,
            Err(error) => {
                let _ = fs::remove_dir_all(&root);
                return Err(error);
            }
        };
        if !init.status.success() {
            let _ = fs::remove_dir_all(&root);
            bail!(
                "Exocore init failed: {}. Set --command to the SDK Exocore CLI if another executable named exocore is on PATH",
                command_failure_text(&init.stderr, &init.stdout),
            );
        }
    }

    let root_text = normalize_path(&root);
    let type_args = vec![
        "type".to_string(),
        "--root".to_string(),
        root_text.clone(),
        "--stdin".to_string(),
        "--dry-run".to_string(),
        "--json".to_string(),
        "--asserted-by".to_string(),
        args.asserted_by.clone(),
    ];
    let result = run_exocore_command(
        &executable,
        &command_prefix,
        type_args.iter().map(String::as_str),
        Some(render_exocore_jsonl(&batch).as_bytes()),
    );
    if temporary_root {
        let _ = fs::remove_dir_all(&root);
    }
    let output = result?;
    let receipt: Value = serde_json::from_slice(&output.stdout).with_context(|| {
        format!(
            "Exocore returned non-JSON output: {}",
            command_failure_text(&output.stderr, &output.stdout)
        )
    })?;
    let report = KnowledgeCheckReport {
        schema: "wikitool.article-knowledge-check@1",
        title,
        relative_path,
        content_sha256: batch.source_hash,
        command: std::iter::once(normalize_path(&executable))
            .chain(command_prefix)
            .chain(type_args)
            .collect(),
        root: root_text,
        receipt,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    let has_errors = report
        .receipt
        .get("errors")
        .and_then(Value::as_array)
        .is_some_and(|errors| !errors.is_empty());
    if !output.status.success() || has_errors {
        bail!(
            "Exocore rejected the knowledge batch: {}",
            command_failure_text(&output.stderr, &output.stdout)
        )
    }
    Ok(())
}

fn run_batch(runtime: &RuntimeOptions, args: ArticleKnowledgeBatchArgs) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let selection = article_selection_from_args(
        &args.titles,
        &args.paths,
        args.titles_file.as_ref(),
        args.changed,
    )?;
    let target_paths = resolve_article_targets(&paths, args.path.as_deref(), &selection, false)?;
    let output_path = resolve_project_output(&paths, &args.output)?;
    let manifest_path = resolve_project_output(&paths, &args.manifest)?;
    if output_path == manifest_path {
        bail!("batch --output and --manifest must be different files");
    }
    let adapter = load_site_adapter(&paths)?;
    let mut jsonl = String::new();
    let mut articles = Vec::new();
    let mut failures = Vec::new();
    let receipts_dir = manifest_path
        .parent()
        .context("batch manifest path has no parent directory")?
        .join("receipts");

    for relative_path in &target_paths {
        let input = paths.project_root.join(relative_path);
        let result = (|| -> Result<KnowledgeBatchArticle> {
            let wikitext = fs::read_to_string(&input)
                .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
            let title = relative_path_to_title(&paths, relative_path)?;
            let batch = build_exocore_batch(
                &title,
                relative_path,
                &wikitext,
                &args.asserted_by,
                &adapter.adapter_id,
            );
            let receipt_key = compute_sha256(&format!("{}\n{}", relative_path, batch.source_hash));
            let receipt_path = receipts_dir.join(format!("{receipt_key}.json"));
            let receipt_relative_path = receipt_path
                .strip_prefix(&paths.project_root)
                .map(normalize_path)
                .unwrap_or_else(|_| normalize_path(&receipt_path));
            let receipt = KnowledgeArticleReceipt {
                schema: "wikitool.article-knowledge-receipt@1",
                status: "ok",
                title: title.clone(),
                relative_path: relative_path.clone(),
                article_id: batch.article_id.clone(),
                source_hash: batch.source_hash.clone(),
                item_count: batch.items.len(),
                adapter_id: adapter.adapter_id.clone(),
                asserted_by: args.asserted_by.clone(),
            };
            atomic_write(
                &receipt_path,
                format!("{}\n", serde_json::to_string_pretty(&receipt)?).as_bytes(),
            )?;
            jsonl.push_str(&render_exocore_jsonl(&batch));
            Ok(KnowledgeBatchArticle {
                title,
                relative_path: relative_path.clone(),
                article_id: batch.article_id,
                source_hash: batch.source_hash,
                item_count: batch.items.len(),
                receipt_path: receipt_relative_path,
            })
        })();
        match result {
            Ok(article) => articles.push(article),
            Err(error) => failures.push(KnowledgeBatchFailure {
                relative_path: relative_path.clone(),
                error: format!("{error:#}"),
            }),
        }
    }

    let jsonl_sha256 = compute_sha256(&jsonl);
    atomic_write(&output_path, jsonl.as_bytes())?;
    let status = if failures.is_empty() {
        "ok"
    } else if articles.is_empty() {
        "failed"
    } else {
        "partial"
    };
    let manifest = KnowledgeBatchManifest {
        schema: "wikitool.knowledge-manifest@1",
        generated_at: wikitool_core::support::now_iso8601_utc(),
        project_root: normalize_path(&paths.project_root),
        adapter_id: adapter.adapter_id,
        asserted_by: args.asserted_by,
        selection,
        output_path: output_path
            .strip_prefix(&paths.project_root)
            .map(normalize_path)
            .unwrap_or_else(|_| normalize_path(&output_path)),
        receipts_dir: receipts_dir
            .strip_prefix(&paths.project_root)
            .map(normalize_path)
            .unwrap_or_else(|_| normalize_path(&receipts_dir)),
        jsonl_sha256,
        target_count: target_paths.len(),
        article_count: articles.len(),
        item_count: articles.iter().map(|article| article.item_count).sum(),
        failure_count: failures.len(),
        status,
        articles,
        failures,
    };
    atomic_write(
        &manifest_path,
        format!("{}\n", serde_json::to_string_pretty(&manifest)?).as_bytes(),
    )?;
    println!(
        "knowledge batch: status={} articles={}/{} items={} failures={} output={} manifest={}",
        manifest.status,
        manifest.article_count,
        manifest.target_count,
        manifest.item_count,
        manifest.failure_count,
        normalize_path(&output_path),
        normalize_path(&manifest_path),
    );
    if !manifest.failures.is_empty() {
        bail!(
            "knowledge batch completed with {} failure(s)",
            manifest.failure_count
        );
    }
    Ok(())
}

fn run_evidence(runtime: &RuntimeOptions, args: ArticleKnowledgeEvidenceArgs) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let input = resolve_input(&paths, &args.path)?;
    let wikitext = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let title = resolve_title(&paths, &input, args.title.as_deref())?;
    let relative_path = input
        .strip_prefix(&paths.project_root)
        .map(normalize_path)
        .unwrap_or_else(|_| normalize_path(&input));
    let registry = build_evidence_registry(&title, &relative_path, &wikitext);
    let output = format!("{}\n", serde_json::to_string_pretty(&registry)?);
    if let Some(path) = args.output {
        let destination = resolve_project_output(&paths, &path)?;
        atomic_write(&destination, output.as_bytes())?;
        println!(
            "knowledge evidence: {} records={} article_source_hash={}",
            normalize_path(&destination),
            registry.records.len(),
            registry.article_source_hash
        );
    } else {
        print!("{output}");
    }
    Ok(())
}

fn run_evidence_verify(
    runtime: &RuntimeOptions,
    args: ArticleKnowledgeEvidenceVerifyArgs,
) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let registry_path = resolve_input(&paths, &args.registry)?;
    let registry: wikitool_core::evidence::EvidenceRegistry = serde_json::from_str(
        &fs::read_to_string(&registry_path)
            .with_context(|| format!("failed to read {}", normalize_path(&registry_path)))?,
    )
    .with_context(|| {
        format!(
            "invalid evidence registry {}",
            normalize_path(&registry_path)
        )
    })?;
    let root = args.root.unwrap_or_else(|| paths.project_root.clone());
    let report = verify_evidence_registry(&registry, &root);
    let output = format!("{}\n", serde_json::to_string_pretty(&report)?);
    if let Some(path) = args.output {
        let destination = resolve_project_output(&paths, &path)?;
        atomic_write(&destination, output.as_bytes())?;
        println!(
            "knowledge evidence verify: {} records={}",
            normalize_path(&destination),
            report.records.len()
        );
    } else {
        print!("{output}");
    }
    if report
        .records
        .iter()
        .any(|record| record.status != "verified")
    {
        bail!("evidence verification has unresolved or unverified records");
    }
    Ok(())
}

fn run_evidence_import_rcase(
    runtime: &RuntimeOptions,
    args: ArticleKnowledgeEvidenceImportRcaseArgs,
) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let input = resolve_input(&paths, &args.file)?;
    let raw = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let export: RcaseEvidenceExport = serde_json::from_str(&raw)
        .with_context(|| format!("invalid rcase evidence export {}", normalize_path(&input)))?;
    let registry = import_rcase_export(export).map_err(|error| anyhow::anyhow!(error))?;
    let destination = resolve_project_output(&paths, &args.output)?;
    atomic_write(
        &destination,
        format!("{}\n", serde_json::to_string_pretty(&registry)?).as_bytes(),
    )?;
    println!(
        "knowledge evidence import-rcase: {} records={}",
        normalize_path(&destination),
        registry.records.len()
    );
    Ok(())
}

#[derive(Debug, Serialize)]
struct ArticleImprovementPacket {
    schema: &'static str,
    title: String,
    relative_path: String,
    article_id: String,
    source_hash: String,
    language_report: Option<Value>,
    evidence_registry: Option<Value>,
    evidence_verification: Option<Value>,
    exocore: Option<Value>,
    disposition: &'static str,
    next_actions: Vec<String>,
}

fn read_optional_json(
    paths: &wikitool_core::runtime::ResolvedPaths,
    path: Option<&Path>,
) -> Result<Option<Value>> {
    let Some(path) = path else { return Ok(None) };
    let input = resolve_input(paths, path)?;
    let raw = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let value = serde_json::from_str(&raw)
        .with_context(|| format!("invalid JSON artifact {}", normalize_path(&input)))?;
    Ok(Some(value))
}

fn require_string_field<'a>(value: &'a Value, field: &str, artifact: &str) -> Result<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .with_context(|| format!("{artifact} is missing a non-empty {field} field"))
}

fn require_bound_artifact(
    value: &Value,
    artifact: &str,
    schema: &str,
    article_id: &str,
    source_hash: &str,
    relative_path: Option<&str>,
) -> Result<()> {
    let actual_schema = require_string_field(value, "schema", artifact)?;
    if actual_schema != schema {
        bail!("{artifact} has schema {actual_schema:?}; expected {schema}");
    }
    let actual_article_id = require_string_field(value, "article_id", artifact)?;
    if actual_article_id != article_id {
        bail!("{artifact} article_id does not match the current article");
    }
    if let Some(relative_path) = relative_path {
        let actual_relative_path = require_string_field(value, "relative_path", artifact)?;
        if actual_relative_path != relative_path {
            bail!("{artifact} relative_path does not match the current article");
        }
    }
    let hash_field = if schema == "wikitool.evidence-registry@1" {
        "article_source_hash"
    } else if schema == "wikitool.evidence-verification@1" {
        "registry_source_hash"
    } else {
        "content_sha256"
    };
    let actual_hash = require_string_field(value, hash_field, artifact)?;
    if actual_hash != source_hash {
        bail!("{artifact} {hash_field} does not match the current article source hash");
    }
    Ok(())
}

fn run_packet(runtime: &RuntimeOptions, args: ArticleKnowledgePacketArgs) -> Result<()> {
    let paths = resolve_runtime_paths(runtime)?;
    let input = resolve_input(&paths, &args.path)?;
    let wikitext = fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", normalize_path(&input)))?;
    let title = resolve_title(&paths, &input, None)?;
    let relative_path = input
        .strip_prefix(&paths.project_root)
        .map(normalize_path)
        .unwrap_or_else(|_| normalize_path(&input));
    let source_hash = compute_sha256(&wikitext);
    let article_id = format!("wikitool:article:{source_hash}");
    let language_report = read_optional_json(&paths, args.language_report.as_deref())?;
    if let Some(report) = language_report.as_ref() {
        require_bound_artifact(
            report,
            "language report",
            "wikitool.article-language-report@1",
            &article_id,
            &source_hash,
            Some(&relative_path),
        )?;
        require_string_field(report, "profile", "language report")?;
        if report.get("findings").and_then(Value::as_object).is_none() {
            bail!("language report findings must be a JSON object");
        }
    }
    let evidence_registry = read_optional_json(&paths, args.evidence.as_deref())?;
    if let Some(registry) = evidence_registry.as_ref() {
        require_bound_artifact(
            registry,
            "evidence registry",
            "wikitool.evidence-registry@1",
            &article_id,
            &source_hash,
            Some(&relative_path),
        )?;
        if registry.get("records").and_then(Value::as_array).is_none() {
            bail!("evidence registry records must be a JSON array");
        }
    }
    let evidence_verification = read_optional_json(&paths, args.evidence_verification.as_deref())?;
    if let Some(report) = evidence_verification.as_ref() {
        require_bound_artifact(
            report,
            "evidence verification report",
            "wikitool.evidence-verification@1",
            &article_id,
            &source_hash,
            None,
        )?;
        if report.get("records").and_then(Value::as_array).is_none() {
            bail!("evidence verification records must be a JSON array");
        }
    }
    let exocore = read_optional_json(&paths, args.exocore.as_deref())?;
    if let Some(report) = exocore.as_ref() {
        require_bound_artifact(
            report,
            "Exocore report",
            "wikitool.article-knowledge-check@1",
            &article_id,
            &source_hash,
            Some(&relative_path),
        )?;
        if report.get("receipt").is_none() {
            bail!("Exocore report is missing its receipt");
        }
    }

    let mut next_actions = Vec::new();
    let mut disposition = "ready-for-human-review";
    if evidence_verification.as_ref().is_some_and(|report| {
        report
            .get("records")
            .and_then(Value::as_array)
            .is_some_and(|records| {
                records
                    .iter()
                    .any(|record| record.get("status").and_then(Value::as_str) != Some("verified"))
            })
    }) {
        disposition = "needs-source";
        next_actions
            .push("Resolve every unverified evidence record before relying on it.".to_string());
    }
    if language_report.as_ref().is_some_and(|report| {
        report
            .get("findings")
            .and_then(|findings| findings.get("findings"))
            .and_then(Value::as_array)
            .is_some_and(|findings| !findings.is_empty())
    }) {
        if disposition == "ready-for-human-review" {
            disposition = "needs-prose";
        }
        next_actions.push("Review Parsley findings against the exact article hash.".to_string());
    }
    if exocore.as_ref().is_some_and(|report| {
        report
            .get("receipt")
            .and_then(|receipt| receipt.get("contradictions"))
            .and_then(Value::as_array)
            .is_some_and(|rows| !rows.is_empty())
    }) {
        disposition = "blocked-by-contradiction";
        next_actions.push("Resolve Exocore contradictions during human review.".to_string());
    }
    if next_actions.is_empty() {
        next_actions
            .push("Review the packet and prepare a Wikitool changeset if appropriate.".to_string());
    }

    let packet = ArticleImprovementPacket {
        schema: "wikitool.article-improvement-packet@1",
        title,
        relative_path,
        article_id,
        source_hash,
        language_report,
        evidence_registry,
        evidence_verification,
        exocore,
        disposition,
        next_actions,
    };
    let output = format!("{}\n", serde_json::to_string_pretty(&packet)?);
    if let Some(path) = args.output {
        let destination = resolve_project_output(&paths, &path)?;
        atomic_write(&destination, output.as_bytes())?;
        println!(
            "knowledge packet: {} disposition={}",
            normalize_path(&destination),
            packet.disposition
        );
    } else {
        print!("{output}");
    }
    Ok(())
}

fn temporary_exocore_root(source_hash: &str) -> Result<PathBuf> {
    let suffix = &source_hash[..12.min(source_hash.len())];
    for attempt in 0..32 {
        let path = env::temp_dir().join(format!(
            "wikitool-exocore-{}-{suffix}-{attempt}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error).with_context(|| {
                    format!(
                        "failed to create temporary Exocore root {}",
                        normalize_path(&path)
                    )
                });
            }
        }
    }
    bail!("could not allocate a temporary Exocore root")
}

fn run_exocore_command<'a, I>(
    executable: &Path,
    prefix: &[String],
    args: I,
    stdin: Option<&[u8]>,
) -> Result<std::process::Output>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut command = Command::new(executable);
    command
        .args(prefix)
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().with_context(|| {
        format!(
            "failed to start Exocore command {}; set --command or WIKITOOL_EXOCORE",
            normalize_path(executable)
        )
    })?;
    if let Some(input) = stdin {
        child
            .stdin
            .take()
            .context("Exocore stdin was not available")?
            .write_all(input)
            .context("failed to send the knowledge batch to Exocore")?;
    }
    child
        .wait_with_output()
        .context("failed to wait for Exocore")
}

fn command_failure_text(stderr: &[u8], stdout: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr).trim().to_string();
    if !stderr.is_empty() {
        return stderr;
    }
    String::from_utf8_lossy(stdout).trim().to_string()
}

fn validate_exocore_capabilities(capabilities: &Value) -> Result<()> {
    let schema = capabilities
        .get("schema")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if schema != "exocore.capabilities@1" {
        bail!("unsupported Exocore capability schema {schema:?}; expected exocore.capabilities@1");
    }
    for (field, expected) in [
        ("noteSchemas", "exocore.note@1"),
        ("relationSchemas", "exocore.relation@1"),
        ("features", "type.dry-run"),
        ("features", "type.quote-resolution"),
    ] {
        let present = capabilities
            .get(field)
            .and_then(Value::as_array)
            .is_some_and(|values| values.iter().any(|value| value.as_str() == Some(expected)));
        if !present {
            bail!("Exocore capability probe is missing required {field} entry {expected:?}");
        }
    }
    Ok(())
}

fn resolve_input(paths: &wikitool_core::runtime::ResolvedPaths, path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        paths.project_root.join(path)
    };
    validate_scoped_path(paths, &absolute)?;
    Ok(absolute)
}

fn resolve_project_output(
    paths: &wikitool_core::runtime::ResolvedPaths,
    path: &Path,
) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        paths.project_root.join(path)
    };
    validate_project_path(paths, &absolute)?;
    Ok(absolute)
}

fn resolve_title(
    paths: &wikitool_core::runtime::ResolvedPaths,
    input: &Path,
    override_title: Option<&str>,
) -> Result<String> {
    if let Some(title) = override_title
        .map(str::trim)
        .filter(|title| !title.is_empty())
    {
        return Ok(title.to_string());
    }
    let relative = input
        .strip_prefix(&paths.project_root)
        .map_err(|_| anyhow::anyhow!("article path is outside the project root"))?;
    relative_path_to_title(paths, &normalize_path(relative))
}

fn format_text_batch(batch: &KnowledgeBatch) -> String {
    format!(
        "knowledge export\ntitle: {}\nrelative_path: {}\narticle_id: {}\nsource_hash: {}\nplain_text_chars: {}\nitems: {}\n",
        batch.title,
        batch.relative_path,
        batch.article_id,
        batch.source_hash,
        batch.plain_text.chars().count(),
        batch.items.len()
    )
}

impl KnowledgeOutputFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::Jsonl => "jsonl",
            Self::Json => "json",
            Self::Text => "text",
        }
    }
}
