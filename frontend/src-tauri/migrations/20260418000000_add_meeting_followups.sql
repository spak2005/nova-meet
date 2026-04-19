-- Add meeting_followups table for storing AI-generated post-meeting follow-up
-- email drafts. One row per meeting (v0); regeneration overwrites in place.
CREATE TABLE IF NOT EXISTS meeting_followups (
    id TEXT PRIMARY KEY NOT NULL,
    meeting_id TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL,                 -- 'generating' | 'ready' | 'error' | 'sent'
    subject TEXT,
    recipients_json TEXT,                 -- JSON array of { name, email }
    body_markdown TEXT,
    action_items_json TEXT,               -- JSON array of { owner, task, due }
    error_message TEXT,
    prompt_version TEXT,                  -- snapshot of PROMPT_VERSION at generation time
    model TEXT,                           -- snapshot of model id (e.g. gpt-5.4-mini)
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    sent_at TEXT,
    FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
);

-- meeting_id is UNIQUE so it already has an implicit index, but add an explicit
-- one for status so we can cheaply find in-flight 'generating' rows on app boot
-- to recover after a crash.
CREATE INDEX IF NOT EXISTS idx_meeting_followups_status ON meeting_followups(status);
