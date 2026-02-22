CREATE TABLE analyses (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_id UUID NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    screenshot_id UUID REFERENCES screenshots(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    body TEXT NOT NULL,
    source_model TEXT,
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_analyses_run ON analyses(run_id);
CREATE INDEX idx_analyses_name ON analyses(run_id, name);
CREATE INDEX idx_analyses_screenshot ON analyses(screenshot_id) WHERE screenshot_id IS NOT NULL;
