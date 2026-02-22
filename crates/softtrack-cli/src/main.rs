use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use softtrack_client::{
    CreatePipelineRequest, CreateProjectRequest, CreateRunRequest, MetricType, MetricUnit,
    RunStatus, SoftTrackClient, SubmitMetricEntry, SubmitMetricsRequest, UpdateRunRequest,
};

#[derive(Parser)]
#[command(name = "softtrack", about = "SoftTrack CLI")]
struct Cli {
    /// SoftTrack server URL
    #[arg(long, env = "SOFTTRACK_SERVER", default_value = "http://localhost:3000")]
    server: String,

    /// API key for authentication
    #[arg(long, env = "SOFTTRACK_API_KEY")]
    api_key: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage runs
    Run {
        #[command(subcommand)]
        action: RunCommands,
    },
    /// Push and query metrics
    Metric {
        #[command(subcommand)]
        action: MetricCommands,
    },
    /// Upload screenshots
    Screenshot {
        #[command(subcommand)]
        action: ScreenshotCommands,
    },
    /// Manage projects
    Project {
        #[command(subcommand)]
        action: ProjectCommands,
    },
    /// Manage pipelines
    Pipeline {
        #[command(subcommand)]
        action: PipelineCommands,
    },
}

#[derive(Subcommand)]
enum RunCommands {
    /// Start a new run
    Start {
        /// Project slug
        #[arg(long, env = "SOFTTRACK_PROJECT")]
        project: String,

        /// Pipeline slug
        #[arg(long, env = "SOFTTRACK_PIPELINE")]
        pipeline: String,

        /// Git commit SHA
        #[arg(long)]
        commit: String,

        /// Git branch name
        #[arg(long)]
        branch: String,

        /// Optional JSON metadata
        #[arg(long)]
        metadata: Option<String>,
    },
    /// Finish an existing run
    Finish {
        /// Project slug
        #[arg(long, env = "SOFTTRACK_PROJECT")]
        project: String,

        /// Pipeline slug
        #[arg(long, env = "SOFTTRACK_PIPELINE")]
        pipeline: String,

        /// Run ID
        #[arg(long)]
        run: String,

        /// Final status (completed or failed)
        #[arg(long)]
        status: String,
    },
    /// List runs for a pipeline
    List {
        /// Project slug
        #[arg(long, env = "SOFTTRACK_PROJECT")]
        project: String,

        /// Pipeline slug
        #[arg(long, env = "SOFTTRACK_PIPELINE")]
        pipeline: String,
    },
}

#[derive(Subcommand)]
enum MetricCommands {
    /// Push a metric for a run
    Push {
        /// Run ID
        #[arg(long)]
        run: String,

        /// Metric name
        #[arg(long)]
        name: String,

        /// Metric type (duration, numeric, percentage, score, size)
        #[arg(long)]
        r#type: String,

        /// Metric value
        #[arg(long)]
        value: f64,

        /// Metric unit (milliseconds, seconds, count, percent, points, bytes, kilobytes, megabytes)
        #[arg(long)]
        unit: String,

        /// Optional context string
        #[arg(long)]
        context: Option<String>,
    },
    /// List metrics for a run
    List {
        /// Run ID
        #[arg(long)]
        run: String,
    },
}

#[derive(Subcommand)]
enum ScreenshotCommands {
    /// Upload a screenshot for a run
    Upload {
        /// Run ID
        #[arg(long)]
        run: String,

        /// Screenshot name
        #[arg(long)]
        name: String,

        /// Optional workflow name
        #[arg(long)]
        workflow: Option<String>,

        /// Path to image file
        #[arg(long)]
        file: PathBuf,
    },
}

#[derive(Subcommand)]
enum ProjectCommands {
    /// List all projects
    List,
    /// Create a new project
    Create {
        /// Project slug
        #[arg(long)]
        slug: String,

        /// Project name
        #[arg(long)]
        name: String,

        /// Optional description
        #[arg(long)]
        description: Option<String>,
    },
}

#[derive(Subcommand)]
enum PipelineCommands {
    /// List pipelines for a project
    List {
        /// Project slug
        #[arg(long, env = "SOFTTRACK_PROJECT")]
        project: String,
    },
    /// Create a new pipeline
    Create {
        /// Project slug
        #[arg(long, env = "SOFTTRACK_PROJECT")]
        project: String,

        /// Pipeline slug
        #[arg(long)]
        slug: String,

        /// Pipeline name
        #[arg(long)]
        name: String,

        /// Optional description
        #[arg(long)]
        description: Option<String>,
    },
}

fn build_client(cli: &Cli) -> SoftTrackClient {
    let mut client = SoftTrackClient::new(&cli.server);
    if let Some(ref key) = cli.api_key {
        client = client.with_api_key(key);
    }
    client
}

fn parse_run_status(s: &str) -> Result<RunStatus> {
    RunStatus::from_str(s)
        .with_context(|| format!("invalid run status '{}', expected: completed, failed, in_progress", s))
}

fn parse_metric_type(s: &str) -> Result<MetricType> {
    MetricType::from_str(s).with_context(|| {
        format!(
            "invalid metric type '{}', expected: duration, numeric, percentage, score, size",
            s
        )
    })
}

fn parse_metric_unit(s: &str) -> Result<MetricUnit> {
    MetricUnit::from_str(s).with_context(|| {
        format!(
            "invalid metric unit '{}', expected: milliseconds, seconds, count, percent, points, bytes, kilobytes, megabytes",
            s
        )
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let client = build_client(&cli);

    match cli.command {
        Commands::Run { action } => match action {
            RunCommands::Start {
                project,
                pipeline,
                commit,
                branch,
                metadata,
            } => {
                let metadata_value = match metadata {
                    Some(ref s) => Some(
                        serde_json::from_str(s)
                            .context("invalid JSON in --metadata")?,
                    ),
                    None => None,
                };

                let run = client
                    .create_run(
                        &project,
                        &pipeline,
                        &CreateRunRequest {
                            commit_sha: commit,
                            branch,
                            metadata: metadata_value,
                        },
                    )
                    .await
                    .context("failed to create run")?;

                println!("{}", serde_json::to_string_pretty(&run)?);
            }
            RunCommands::Finish {
                project,
                pipeline,
                run,
                status,
            } => {
                let status = parse_run_status(&status)?;
                let updated = client
                    .update_run(
                        &project,
                        &pipeline,
                        &run,
                        &UpdateRunRequest { status },
                    )
                    .await
                    .context("failed to update run")?;

                println!("{}", serde_json::to_string_pretty(&updated)?);
            }
            RunCommands::List { project, pipeline } => {
                let runs = client
                    .list_runs(&project, &pipeline)
                    .await
                    .context("failed to list runs")?;

                println!("{}", serde_json::to_string_pretty(&runs)?);
            }
        },
        Commands::Metric { action } => match action {
            MetricCommands::Push {
                run,
                name,
                r#type,
                value,
                unit,
                context,
            } => {
                let metric_type = parse_metric_type(&r#type)?;
                let metric_unit = parse_metric_unit(&unit)?;

                let metrics = client
                    .submit_metrics(
                        &run,
                        &SubmitMetricsRequest {
                            metrics: vec![SubmitMetricEntry {
                                name,
                                metric_type,
                                value,
                                unit: metric_unit,
                                context,
                            }],
                        },
                    )
                    .await
                    .context("failed to submit metric")?;

                println!("{}", serde_json::to_string_pretty(&metrics)?);
            }
            MetricCommands::List { run } => {
                let metrics = client
                    .get_run_metrics(&run)
                    .await
                    .context("failed to list metrics")?;

                println!("{}", serde_json::to_string_pretty(&metrics)?);
            }
        },
        Commands::Screenshot { action } => match action {
            ScreenshotCommands::Upload {
                run,
                name,
                workflow,
                file,
            } => {
                let screenshot = client
                    .upload_screenshot(
                        &run,
                        &name,
                        workflow.as_deref(),
                        &file,
                    )
                    .await
                    .context("failed to upload screenshot")?;

                println!("{}", serde_json::to_string_pretty(&screenshot)?);
            }
        },
        Commands::Project { action } => match action {
            ProjectCommands::List => {
                let projects = client
                    .list_projects()
                    .await
                    .context("failed to list projects")?;

                println!("{}", serde_json::to_string_pretty(&projects)?);
            }
            ProjectCommands::Create {
                slug,
                name,
                description,
            } => {
                let project = client
                    .create_project(&CreateProjectRequest {
                        slug,
                        name,
                        description,
                    })
                    .await
                    .context("failed to create project")?;

                println!("{}", serde_json::to_string_pretty(&project)?);
            }
        },
        Commands::Pipeline { action } => match action {
            PipelineCommands::List { project } => {
                let pipelines = client
                    .list_pipelines(&project)
                    .await
                    .context("failed to list pipelines")?;

                println!("{}", serde_json::to_string_pretty(&pipelines)?);
            }
            PipelineCommands::Create {
                project,
                slug,
                name,
                description,
            } => {
                let pipeline = client
                    .create_pipeline(
                        &project,
                        &CreatePipelineRequest {
                            slug,
                            name,
                            description,
                        },
                    )
                    .await
                    .context("failed to create pipeline")?;

                println!("{}", serde_json::to_string_pretty(&pipeline)?);
            }
        },
    }

    Ok(())
}
