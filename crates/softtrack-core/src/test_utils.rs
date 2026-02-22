//! In-memory repository and storage implementations for testing.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::Utc;
use tokio::sync::RwLock;

use crate::models::*;
use crate::repositories::*;
use crate::storage::{BlobStorage, StorageError};

// ---------------------------------------------------------------------------
// InMemoryProjectRepo
// ---------------------------------------------------------------------------

pub struct InMemoryProjectRepo {
    projects: RwLock<HashMap<ProjectId, Project>>,
}

impl InMemoryProjectRepo {
    pub fn new() -> Self {
        Self {
            projects: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl ProjectRepo for InMemoryProjectRepo {
    async fn create(&self, project: &NewProject) -> Result<Project, RepoError> {
        let mut store = self.projects.write().await;

        // Check slug uniqueness.
        if store.values().any(|p| p.slug == project.slug) {
            return Err(RepoError::Conflict(format!(
                "project with slug '{}' already exists",
                project.slug
            )));
        }

        let now = Utc::now();
        let p = Project {
            id: ProjectId::new(),
            slug: project.slug.clone(),
            name: project.name.clone(),
            description: project.description.clone(),
            created_at: now,
            updated_at: now,
        };
        store.insert(p.id, p.clone());
        Ok(p)
    }

    async fn get_by_id(&self, id: ProjectId) -> Result<Project, RepoError> {
        self.projects
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn get_by_slug(&self, slug: &str) -> Result<Project, RepoError> {
        self.projects
            .read()
            .await
            .values()
            .find(|p| p.slug == slug)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn list(&self, pagination: &Pagination) -> Result<Vec<Project>, RepoError> {
        let store = self.projects.read().await;
        let mut items: Vec<Project> = store.values().cloned().collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        let result = items
            .into_iter()
            .skip(pagination.offset as usize)
            .take(pagination.limit as usize)
            .collect();
        Ok(result)
    }

    async fn update(
        &self,
        id: ProjectId,
        update: &UpdateProject,
    ) -> Result<Project, RepoError> {
        let mut store = self.projects.write().await;
        let project = store.get_mut(&id).ok_or(RepoError::NotFound)?;

        if let Some(ref name) = update.name {
            project.name = name.clone();
        }
        if let Some(ref description) = update.description {
            project.description = Some(description.clone());
        }
        project.updated_at = Utc::now();

        Ok(project.clone())
    }

    async fn delete(&self, id: ProjectId) -> Result<(), RepoError> {
        let mut store = self.projects.write().await;
        store.remove(&id).ok_or(RepoError::NotFound)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// InMemoryPipelineRepo
// ---------------------------------------------------------------------------

pub struct InMemoryPipelineRepo {
    pipelines: RwLock<HashMap<PipelineId, Pipeline>>,
}

impl InMemoryPipelineRepo {
    pub fn new() -> Self {
        Self {
            pipelines: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl PipelineRepo for InMemoryPipelineRepo {
    async fn create(&self, pipeline: &NewPipeline) -> Result<Pipeline, RepoError> {
        let mut store = self.pipelines.write().await;

        // Check (project_id, slug) uniqueness.
        if store
            .values()
            .any(|p| p.project_id == pipeline.project_id && p.slug == pipeline.slug)
        {
            return Err(RepoError::Conflict(format!(
                "pipeline with slug '{}' already exists in project",
                pipeline.slug
            )));
        }

        let now = Utc::now();
        let p = Pipeline {
            id: PipelineId::new(),
            project_id: pipeline.project_id,
            slug: pipeline.slug.clone(),
            name: pipeline.name.clone(),
            description: pipeline.description.clone(),
            created_at: now,
        };
        store.insert(p.id, p.clone());
        Ok(p)
    }

    async fn get_by_id(&self, id: PipelineId) -> Result<Pipeline, RepoError> {
        self.pipelines
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn get_by_slug(
        &self,
        project_id: ProjectId,
        slug: &str,
    ) -> Result<Pipeline, RepoError> {
        self.pipelines
            .read()
            .await
            .values()
            .find(|p| p.project_id == project_id && p.slug == slug)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn list_by_project(
        &self,
        project_id: ProjectId,
        pagination: &Pagination,
    ) -> Result<Vec<Pipeline>, RepoError> {
        let store = self.pipelines.read().await;
        let mut items: Vec<Pipeline> = store
            .values()
            .filter(|p| p.project_id == project_id)
            .cloned()
            .collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        let result = items
            .into_iter()
            .skip(pagination.offset as usize)
            .take(pagination.limit as usize)
            .collect();
        Ok(result)
    }

    async fn update(
        &self,
        id: PipelineId,
        update: &UpdatePipeline,
    ) -> Result<Pipeline, RepoError> {
        let mut store = self.pipelines.write().await;
        let pipeline = store.get_mut(&id).ok_or(RepoError::NotFound)?;

        if let Some(ref name) = update.name {
            pipeline.name = name.clone();
        }
        if let Some(ref description) = update.description {
            pipeline.description = Some(description.clone());
        }

        Ok(pipeline.clone())
    }

    async fn delete(&self, id: PipelineId) -> Result<(), RepoError> {
        let mut store = self.pipelines.write().await;
        store.remove(&id).ok_or(RepoError::NotFound)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// InMemoryRunRepo
// ---------------------------------------------------------------------------

pub struct InMemoryRunRepo {
    runs: RwLock<HashMap<RunId, Run>>,
}

impl InMemoryRunRepo {
    pub fn new() -> Self {
        Self {
            runs: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl RunRepo for InMemoryRunRepo {
    async fn create(&self, run: &NewRun) -> Result<Run, RepoError> {
        let now = Utc::now();
        let r = Run {
            id: RunId::new(),
            pipeline_id: run.pipeline_id,
            commit_sha: run.commit_sha.clone(),
            branch: run.branch.clone(),
            started_at: now,
            finished_at: None,
            status: RunStatus::InProgress,
            metadata: run.metadata.clone(),
            created_at: now,
        };
        self.runs.write().await.insert(r.id, r.clone());
        Ok(r)
    }

    async fn get_by_id(&self, id: RunId) -> Result<Run, RepoError> {
        self.runs
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn list_by_pipeline(
        &self,
        pipeline_id: PipelineId,
        filter: &RunFilter,
    ) -> Result<Vec<Run>, RepoError> {
        let store = self.runs.read().await;
        let mut items: Vec<Run> = store
            .values()
            .filter(|r| r.pipeline_id == pipeline_id)
            .filter(|r| {
                if let Some(ref branch) = filter.branch {
                    r.branch == *branch
                } else {
                    true
                }
            })
            .filter(|r| {
                if let Some(ref status) = filter.status {
                    r.status == *status
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at)); // newest first
        let offset = filter.offset.unwrap_or(0) as usize;
        let limit = filter.limit.unwrap_or(50) as usize;
        let result = items.into_iter().skip(offset).take(limit).collect();
        Ok(result)
    }

    async fn update_status(
        &self,
        id: RunId,
        status: RunStatus,
        finished_at: Option<chrono::DateTime<Utc>>,
    ) -> Result<(), RepoError> {
        let mut store = self.runs.write().await;
        let run = store.get_mut(&id).ok_or(RepoError::NotFound)?;
        run.status = status;
        run.finished_at = finished_at;
        Ok(())
    }

    async fn get_by_commit(
        &self,
        pipeline_id: PipelineId,
        sha: &str,
    ) -> Result<Vec<Run>, RepoError> {
        let store = self.runs.read().await;
        let items: Vec<Run> = store
            .values()
            .filter(|r| r.pipeline_id == pipeline_id && r.commit_sha == sha)
            .cloned()
            .collect();
        Ok(items)
    }
}

// ---------------------------------------------------------------------------
// InMemoryMetricRepo
// ---------------------------------------------------------------------------

pub struct InMemoryMetricRepo {
    metrics: RwLock<HashMap<MetricId, Metric>>,
    /// Mapping from RunId to PipelineId, used by `get_history` to filter
    /// metrics that belong to runs of a specific pipeline. Populated via
    /// the `register_run` helper method.
    run_pipelines: RwLock<HashMap<RunId, PipelineId>>,
}

impl InMemoryMetricRepo {
    pub fn new() -> Self {
        Self {
            metrics: RwLock::new(HashMap::new()),
            run_pipelines: RwLock::new(HashMap::new()),
        }
    }

    /// Register a run-to-pipeline mapping so that `get_history` can resolve
    /// which pipeline a metric's run belongs to. Call this in tests after
    /// creating runs.
    pub async fn register_run(&self, run_id: RunId, pipeline_id: PipelineId) {
        self.run_pipelines
            .write()
            .await
            .insert(run_id, pipeline_id);
    }
}

#[async_trait]
impl MetricRepo for InMemoryMetricRepo {
    async fn create_batch(&self, metrics: &[NewMetric]) -> Result<Vec<Metric>, RepoError> {
        let now = Utc::now();
        let mut store = self.metrics.write().await;
        let mut created = Vec::with_capacity(metrics.len());

        for m in metrics {
            let metric = Metric {
                id: MetricId::new(),
                run_id: m.run_id,
                name: m.name.clone(),
                metric_type: m.metric_type,
                value: m.value,
                unit: m.unit,
                context: m.context.clone(),
                recorded_at: now,
            };
            store.insert(metric.id, metric.clone());
            created.push(metric);
        }

        Ok(created)
    }

    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Metric>, RepoError> {
        let store = self.metrics.read().await;
        let items: Vec<Metric> = store
            .values()
            .filter(|m| m.run_id == run_id)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn get_history(
        &self,
        pipeline_id: PipelineId,
        metric_name: &str,
        limit: u32,
    ) -> Result<Vec<Metric>, RepoError> {
        let metrics_store = self.metrics.read().await;
        let run_map = self.run_pipelines.read().await;

        let mut items: Vec<Metric> = metrics_store
            .values()
            .filter(|m| {
                m.name == metric_name
                    && run_map
                        .get(&m.run_id)
                        .map(|pid| *pid == pipeline_id)
                        .unwrap_or(false)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.recorded_at.cmp(&a.recorded_at)); // newest first
        items.truncate(limit as usize);
        Ok(items)
    }

    async fn compare_runs(
        &self,
        run_a: RunId,
        run_b: RunId,
    ) -> Result<Vec<MetricComparison>, RepoError> {
        let store = self.metrics.read().await;

        let metrics_a: HashMap<&str, &Metric> = store
            .values()
            .filter(|m| m.run_id == run_a)
            .map(|m| (m.name.as_str(), m))
            .collect();

        let metrics_b: HashMap<&str, &Metric> = store
            .values()
            .filter(|m| m.run_id == run_b)
            .map(|m| (m.name.as_str(), m))
            .collect();

        let mut comparisons = Vec::new();
        for (name, ma) in &metrics_a {
            if let Some(mb) = metrics_b.get(name) {
                let delta = mb.value - ma.value;
                let delta_percentage = if ma.value != 0.0 {
                    (delta / ma.value) * 100.0
                } else {
                    0.0
                };
                comparisons.push(MetricComparison {
                    metric_name: name.to_string(),
                    metric_type: ma.metric_type,
                    unit: ma.unit,
                    value_a: ma.value,
                    value_b: mb.value,
                    delta,
                    delta_percentage,
                });
            }
        }

        comparisons.sort_by(|a, b| a.metric_name.cmp(&b.metric_name));
        Ok(comparisons)
    }
}

// ---------------------------------------------------------------------------
// InMemoryScreenshotRepo
// ---------------------------------------------------------------------------

pub struct InMemoryScreenshotRepo {
    screenshots: RwLock<HashMap<ScreenshotId, Screenshot>>,
}

impl InMemoryScreenshotRepo {
    pub fn new() -> Self {
        Self {
            screenshots: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl ScreenshotRepo for InMemoryScreenshotRepo {
    async fn create(&self, screenshot: &NewScreenshot) -> Result<Screenshot, RepoError> {
        let now = Utc::now();
        let s = Screenshot {
            id: ScreenshotId::new(),
            run_id: screenshot.run_id,
            name: screenshot.name.clone(),
            workflow: screenshot.workflow.clone(),
            storage_key: screenshot.storage_key.clone(),
            content_hash: screenshot.content_hash.clone(),
            width: screenshot.width,
            height: screenshot.height,
            format: screenshot.format,
            file_size: screenshot.file_size,
            captured_at: now,
        };
        self.screenshots.write().await.insert(s.id, s.clone());
        Ok(s)
    }

    async fn get_by_id(&self, id: ScreenshotId) -> Result<Screenshot, RepoError> {
        self.screenshots
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Screenshot>, RepoError> {
        let store = self.screenshots.read().await;
        let items: Vec<Screenshot> = store
            .values()
            .filter(|s| s.run_id == run_id)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn find_matching(
        &self,
        run_id: RunId,
        name: &str,
        workflow: Option<&str>,
    ) -> Result<Option<Screenshot>, RepoError> {
        let store = self.screenshots.read().await;
        let found = store
            .values()
            .find(|s| {
                s.run_id == run_id
                    && s.name == name
                    && s.workflow.as_deref() == workflow
            })
            .cloned();
        Ok(found)
    }
}

// ---------------------------------------------------------------------------
// InMemoryAnalysisRepo
// ---------------------------------------------------------------------------

pub struct InMemoryAnalysisRepo {
    analyses: RwLock<HashMap<AnalysisId, Analysis>>,
    /// Mapping from RunId to PipelineId, used by `get_history` to filter
    /// analyses that belong to runs of a specific pipeline. Populated via
    /// the `register_run` helper method.
    run_pipelines: RwLock<HashMap<RunId, PipelineId>>,
}

impl InMemoryAnalysisRepo {
    pub fn new() -> Self {
        Self {
            analyses: RwLock::new(HashMap::new()),
            run_pipelines: RwLock::new(HashMap::new()),
        }
    }

    /// Register a run-to-pipeline mapping so that `get_history` can resolve
    /// which pipeline an analysis's run belongs to. Call this in tests after
    /// creating runs.
    pub async fn register_run(&self, run_id: RunId, pipeline_id: PipelineId) {
        self.run_pipelines
            .write()
            .await
            .insert(run_id, pipeline_id);
    }
}

#[async_trait]
impl AnalysisRepo for InMemoryAnalysisRepo {
    async fn create_batch(&self, analyses: &[NewAnalysis]) -> Result<Vec<Analysis>, RepoError> {
        let now = Utc::now();
        let mut store = self.analyses.write().await;
        let mut created = Vec::with_capacity(analyses.len());

        for a in analyses {
            let analysis = Analysis {
                id: AnalysisId::new(),
                run_id: a.run_id,
                screenshot_id: a.screenshot_id,
                name: a.name.clone(),
                body: a.body.clone(),
                source_model: a.source_model.clone(),
                metadata: a.metadata.clone(),
                created_at: now,
            };
            store.insert(analysis.id, analysis.clone());
            created.push(analysis);
        }

        Ok(created)
    }

    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Analysis>, RepoError> {
        let store = self.analyses.read().await;
        let items: Vec<Analysis> = store
            .values()
            .filter(|a| a.run_id == run_id)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn get_history(
        &self,
        pipeline_id: PipelineId,
        name: &str,
        limit: u32,
    ) -> Result<Vec<Analysis>, RepoError> {
        let analyses_store = self.analyses.read().await;
        let run_map = self.run_pipelines.read().await;

        let mut items: Vec<Analysis> = analyses_store
            .values()
            .filter(|a| {
                a.name == name
                    && run_map
                        .get(&a.run_id)
                        .map(|pid| *pid == pipeline_id)
                        .unwrap_or(false)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at)); // newest first
        items.truncate(limit as usize);
        Ok(items)
    }

    async fn compare_runs(
        &self,
        run_a: RunId,
        run_b: RunId,
    ) -> Result<Vec<AnalysisComparison>, RepoError> {
        let store = self.analyses.read().await;

        let analyses_a: HashMap<&str, &Analysis> = store
            .values()
            .filter(|a| a.run_id == run_a)
            .map(|a| (a.name.as_str(), a))
            .collect();

        let analyses_b: HashMap<&str, &Analysis> = store
            .values()
            .filter(|a| a.run_id == run_b)
            .map(|a| (a.name.as_str(), a))
            .collect();

        let mut comparisons = Vec::new();
        for (name, aa) in &analyses_a {
            if let Some(ab) = analyses_b.get(name) {
                comparisons.push(AnalysisComparison {
                    analysis_name: name.to_string(),
                    body_a: aa.body.clone(),
                    body_b: ab.body.clone(),
                    source_model_a: aa.source_model.clone(),
                    source_model_b: ab.source_model.clone(),
                });
            }
        }

        comparisons.sort_by(|a, b| a.analysis_name.cmp(&b.analysis_name));
        Ok(comparisons)
    }
}

// ---------------------------------------------------------------------------
// InMemoryBaselineRepo
// ---------------------------------------------------------------------------

pub struct InMemoryBaselineRepo {
    baselines: RwLock<HashMap<PipelineId, Baseline>>,
}

impl InMemoryBaselineRepo {
    pub fn new() -> Self {
        Self {
            baselines: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl BaselineRepo for InMemoryBaselineRepo {
    async fn set(&self, baseline: &NewBaseline) -> Result<Baseline, RepoError> {
        let now = Utc::now();
        let b = Baseline {
            id: BaselineId::new(),
            pipeline_id: baseline.pipeline_id,
            run_id: baseline.run_id,
            set_by: baseline.set_by,
            created_at: now,
            note: baseline.note.clone(),
        };
        // Upsert: replace any existing baseline for this pipeline.
        self.baselines
            .write()
            .await
            .insert(baseline.pipeline_id, b.clone());
        Ok(b)
    }

    async fn get_by_pipeline(
        &self,
        pipeline_id: PipelineId,
    ) -> Result<Option<Baseline>, RepoError> {
        Ok(self.baselines.read().await.get(&pipeline_id).cloned())
    }

    async fn delete(&self, pipeline_id: PipelineId) -> Result<(), RepoError> {
        self.baselines.write().await.remove(&pipeline_id);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// InMemoryUserRepo
// ---------------------------------------------------------------------------

pub struct InMemoryUserRepo {
    users: RwLock<HashMap<UserId, User>>,
}

impl InMemoryUserRepo {
    pub fn new() -> Self {
        Self {
            users: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl UserRepo for InMemoryUserRepo {
    async fn create(&self, user: &NewUser) -> Result<User, RepoError> {
        let now = Utc::now();
        let u = User {
            id: UserId::new(),
            email: user.email.clone(),
            display_name: user.display_name.clone(),
            avatar_url: user.avatar_url.clone(),
            oauth_provider: user.oauth_provider.clone(),
            oauth_id: user.oauth_id.clone(),
            created_at: now,
            last_login: None,
        };
        self.users.write().await.insert(u.id, u.clone());
        Ok(u)
    }

    async fn get_by_id(&self, id: UserId) -> Result<User, RepoError> {
        self.users
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        Ok(self
            .users
            .read()
            .await
            .values()
            .find(|u| u.email == email)
            .cloned())
    }

    async fn get_by_oauth(
        &self,
        provider: &str,
        oauth_id: &str,
    ) -> Result<Option<User>, RepoError> {
        Ok(self
            .users
            .read()
            .await
            .values()
            .find(|u| {
                u.oauth_provider.as_deref() == Some(provider)
                    && u.oauth_id.as_deref() == Some(oauth_id)
            })
            .cloned())
    }

    async fn update_last_login(&self, id: UserId) -> Result<(), RepoError> {
        let mut store = self.users.write().await;
        let user = store.get_mut(&id).ok_or(RepoError::NotFound)?;
        user.last_login = Some(Utc::now());
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// InMemoryApiKeyRepo
// ---------------------------------------------------------------------------

pub struct InMemoryApiKeyRepo {
    keys: RwLock<HashMap<ApiKeyId, ApiKey>>,
}

impl InMemoryApiKeyRepo {
    pub fn new() -> Self {
        Self {
            keys: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl ApiKeyRepo for InMemoryApiKeyRepo {
    async fn create(&self, key: &NewApiKey) -> Result<ApiKey, RepoError> {
        let now = Utc::now();
        let k = ApiKey {
            id: ApiKeyId::new(),
            project_id: key.project_id,
            name: key.name.clone(),
            key_hash: key.key_hash.clone(),
            key_prefix: key.key_prefix.clone(),
            created_by: key.created_by,
            created_at: now,
            last_used_at: None,
            expires_at: key.expires_at,
            revoked: false,
        };
        self.keys.write().await.insert(k.id, k.clone());
        Ok(k)
    }

    async fn get_by_id(&self, id: ApiKeyId) -> Result<ApiKey, RepoError> {
        self.keys
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or(RepoError::NotFound)
    }

    async fn list_by_project(&self, project_id: ProjectId) -> Result<Vec<ApiKey>, RepoError> {
        let store = self.keys.read().await;
        let items: Vec<ApiKey> = store
            .values()
            .filter(|k| k.project_id == project_id)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn get_by_prefix(&self, prefix: &str) -> Result<Vec<ApiKey>, RepoError> {
        let store = self.keys.read().await;
        let items: Vec<ApiKey> = store
            .values()
            .filter(|k| k.key_prefix == prefix)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn revoke(&self, id: ApiKeyId) -> Result<(), RepoError> {
        let mut store = self.keys.write().await;
        let key = store.get_mut(&id).ok_or(RepoError::NotFound)?;
        key.revoked = true;
        Ok(())
    }

    async fn update_last_used(&self, id: ApiKeyId) -> Result<(), RepoError> {
        let mut store = self.keys.write().await;
        let key = store.get_mut(&id).ok_or(RepoError::NotFound)?;
        key.last_used_at = Some(Utc::now());
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// InMemoryProjectMemberRepo
// ---------------------------------------------------------------------------

pub struct InMemoryProjectMemberRepo {
    members: RwLock<HashMap<(ProjectId, UserId), ProjectMember>>,
}

impl InMemoryProjectMemberRepo {
    pub fn new() -> Self {
        Self {
            members: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl ProjectMemberRepo for InMemoryProjectMemberRepo {
    async fn add_member(
        &self,
        member: &NewProjectMember,
    ) -> Result<ProjectMember, RepoError> {
        let now = Utc::now();
        let pm = ProjectMember {
            project_id: member.project_id,
            user_id: member.user_id,
            role: member.role,
            added_at: now,
        };
        self.members
            .write()
            .await
            .insert((pm.project_id, pm.user_id), pm.clone());
        Ok(pm)
    }

    async fn get_member(
        &self,
        project_id: ProjectId,
        user_id: UserId,
    ) -> Result<Option<ProjectMember>, RepoError> {
        Ok(self
            .members
            .read()
            .await
            .get(&(project_id, user_id))
            .cloned())
    }

    async fn list_by_project(
        &self,
        project_id: ProjectId,
    ) -> Result<Vec<ProjectMember>, RepoError> {
        let store = self.members.read().await;
        let items: Vec<ProjectMember> = store
            .values()
            .filter(|m| m.project_id == project_id)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn update_role(
        &self,
        project_id: ProjectId,
        user_id: UserId,
        role: ProjectRole,
    ) -> Result<(), RepoError> {
        let mut store = self.members.write().await;
        let member = store
            .get_mut(&(project_id, user_id))
            .ok_or(RepoError::NotFound)?;
        member.role = role;
        Ok(())
    }

    async fn remove_member(
        &self,
        project_id: ProjectId,
        user_id: UserId,
    ) -> Result<(), RepoError> {
        self.members
            .write()
            .await
            .remove(&(project_id, user_id))
            .ok_or(RepoError::NotFound)?;
        Ok(())
    }

    async fn list_by_user(&self, user_id: UserId) -> Result<Vec<ProjectMember>, RepoError> {
        let store = self.members.read().await;
        let mut items: Vec<ProjectMember> = store
            .values()
            .filter(|m| m.user_id == user_id)
            .cloned()
            .collect();
        items.sort_by(|a, b| a.added_at.cmp(&b.added_at));
        Ok(items)
    }
}

// ---------------------------------------------------------------------------
// InMemoryBlobStorage
// ---------------------------------------------------------------------------

pub struct InMemoryBlobStorage {
    /// Maps storage key to (data, content_type).
    blobs: RwLock<HashMap<String, (Vec<u8>, String)>>,
}

impl InMemoryBlobStorage {
    pub fn new() -> Self {
        Self {
            blobs: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl BlobStorage for InMemoryBlobStorage {
    async fn put(
        &self,
        key: &str,
        data: &[u8],
        content_type: &str,
    ) -> Result<(), StorageError> {
        self.blobs
            .write()
            .await
            .insert(key.to_string(), (data.to_vec(), content_type.to_string()));
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        self.blobs
            .read()
            .await
            .get(key)
            .map(|(data, _)| data.clone())
            .ok_or_else(|| StorageError::NotFound(key.to_string()))
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.blobs
            .write()
            .await
            .remove(key)
            .ok_or_else(|| StorageError::NotFound(key.to_string()))?;
        Ok(())
    }

    async fn exists(&self, key: &str) -> Result<bool, StorageError> {
        Ok(self.blobs.read().await.contains_key(key))
    }
}
