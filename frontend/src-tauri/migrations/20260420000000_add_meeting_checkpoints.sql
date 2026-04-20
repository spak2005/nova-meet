-- Add post-meeting checkpoints: the bulleted next-steps card surfaced at
-- the top-right after recording ends. Two tables:
--   meeting_checkpoint_jobs  one row per meeting tracking generation status
--                            + dismissal state
--   meeting_checkpoints      N rows per meeting, one per checkpoint item

CREATE TABLE IF NOT EXISTS meeting_checkpoint_jobs (
    id TEXT PRIMARY KEY NOT NULL,
    meeting_id TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL,                 -- 'generating' | 'ready' | 'error'
    error_message TEXT,
    prompt_version TEXT,                  -- snapshot of PROMPT_VERSION at generation time
    model TEXT,                           -- snapshot of model id (e.g. gpt-5.4-mini)
    dismissed_at TEXT,                    -- set when user hits X on the card
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
);

-- Explicit index on status so we can cheaply find in-flight 'generating'
-- rows on app boot to recover after a crash.
CREATE INDEX IF NOT EXISTS idx_meeting_checkpoint_jobs_status
    ON meeting_checkpoint_jobs(status);

CREATE TABLE IF NOT EXISTS meeting_checkpoints (
    id TEXT PRIMARY KEY NOT NULL,
    meeting_id TEXT NOT NULL,
    owner TEXT,                           -- nullable; null when owner is unclear
    task TEXT NOT NULL,                   -- imperative verb phrase
    due TEXT,                             -- free-form timeframe; null when none stated
    done INTEGER NOT NULL DEFAULT 0,      -- 0/1 boolean for checkoff state
    order_index INTEGER NOT NULL,         -- preserves the order the model emitted
    created_at TEXT NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_meeting_checkpoints_meeting_id
    ON meeting_checkpoints(meeting_id);
