-- Privacy audit log — records sensitive actions without storing actual content
CREATE TABLE IF NOT EXISTS audit_events (
  id TEXT PRIMARY KEY NOT NULL,
  event_type TEXT NOT NULL,
  provider_id TEXT,
  model TEXT,
  context_categories_json TEXT NOT NULL DEFAULT '[]',
  item_count INTEGER NOT NULL DEFAULT 0,
  safe_metadata_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_type ON audit_events(event_type, created_at DESC);

-- Cleanup trigger: keep at most 1000 audit events (rolling window)
CREATE TRIGGER IF NOT EXISTS audit_cleanup AFTER INSERT ON audit_events
WHEN (SELECT COUNT(*) FROM audit_events) > 1000
BEGIN
  DELETE FROM audit_events WHERE id IN (
    SELECT id FROM audit_events ORDER BY created_at ASC LIMIT 100
  );
END;
