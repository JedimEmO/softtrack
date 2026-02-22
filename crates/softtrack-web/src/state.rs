use futures_signals::signal::Mutable;
use futures_signals::signal_vec::MutableVec;

use crate::models::*;
use crate::router::Route;

pub struct AppState {
    pub route: Mutable<Route>,
    pub current_user: Mutable<Option<User>>,
    pub auth_token: Mutable<Option<String>>,
    pub sidebar_collapsed: Mutable<bool>,

    // Data (populated per-page)
    pub projects: MutableVec<Project>,
    pub current_project: Mutable<Option<Project>>,
    pub pipelines: MutableVec<Pipeline>,
    pub current_pipeline: Mutable<Option<Pipeline>>,
    pub runs: MutableVec<Run>,
    pub current_run: Mutable<Option<Run>>,
    pub current_run_metrics: MutableVec<Metric>,
    pub current_run_screenshots: MutableVec<Screenshot>,
    pub current_run_analyses: MutableVec<Analysis>,
    pub metric_comparisons: MutableVec<MetricComparison>,
    pub analysis_comparisons: MutableVec<AnalysisComparison>,

    // Filters & selection
    pub selected_run_ids: MutableVec<String>,
    pub run_branch_filter: Mutable<Option<String>>,
    pub run_status_filter: Mutable<Option<String>>,

    // Loading state
    pub loading: Mutable<bool>,
    pub error: Mutable<Option<String>>,

    // API keys
    pub api_keys: MutableVec<ApiKeyResponse>,

    // Members
    pub members: MutableVec<MemberResponse>,

    // Baseline
    pub current_baseline: Mutable<Option<Baseline>>,

    // Compare runs (screenshots loaded separately)
    pub compare_screenshots_a: MutableVec<Screenshot>,
    pub compare_screenshots_b: MutableVec<Screenshot>,
}

impl AppState {
    pub fn new() -> Self {
        // Try to restore auth token from localStorage
        let stored_token = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item("softtrack_token").ok().flatten());

        Self {
            route: Mutable::new(Route::ProjectList),
            current_user: Mutable::new(None),
            auth_token: Mutable::new(stored_token),
            sidebar_collapsed: Mutable::new(false),

            projects: MutableVec::new(),
            current_project: Mutable::new(None),
            pipelines: MutableVec::new(),
            current_pipeline: Mutable::new(None),
            runs: MutableVec::new(),
            current_run: Mutable::new(None),
            current_run_metrics: MutableVec::new(),
            current_run_screenshots: MutableVec::new(),
            current_run_analyses: MutableVec::new(),
            metric_comparisons: MutableVec::new(),
            analysis_comparisons: MutableVec::new(),

            selected_run_ids: MutableVec::new(),
            run_branch_filter: Mutable::new(None),
            run_status_filter: Mutable::new(None),

            loading: Mutable::new(false),
            error: Mutable::new(None),

            api_keys: MutableVec::new(),

            members: MutableVec::new(),

            current_baseline: Mutable::new(None),

            compare_screenshots_a: MutableVec::new(),
            compare_screenshots_b: MutableVec::new(),
        }
    }

    pub fn save_token(&self, token: &str) {
        self.auth_token.set(Some(token.to_string()));
        if let Some(storage) = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
        {
            let _ = storage.set_item("softtrack_token", token);
        }
    }

    pub fn clear_auth(&self) {
        self.auth_token.set(None);
        self.current_user.set(None);
        if let Some(storage) = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
        {
            let _ = storage.remove_item("softtrack_token");
        }
    }
}
