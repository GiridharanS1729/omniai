-- Initial schema for OmniAI
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;

-- Schema version tracking
CREATE TABLE IF NOT EXISTS schema_metadata (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO schema_metadata (key, value) VALUES ('version', '1');

-- Settings key-value store (non-sensitive preferences only)
CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Provider configurations (no secrets stored here)
CREATE TABLE IF NOT EXISTS provider_configurations (
  id TEXT PRIMARY KEY NOT NULL,
  provider_type TEXT NOT NULL,
  display_name TEXT NOT NULL,
  base_url TEXT,
  selected_model TEXT,
  options_json TEXT NOT NULL DEFAULT '{}',
  has_api_key INTEGER NOT NULL DEFAULT 0,
  last_validated_at TEXT,
  is_active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO provider_configurations (id, provider_type, display_name, base_url, selected_model, options_json, has_api_key)
VALUES (
  'gemini-default',
  'gemini',
  'Gemini',
  NULL,
  'gemini-2.5-flash',
  '{}',
  0
);

-- Workspaces
CREATE TABLE IF NOT EXISTS workspaces (
  id TEXT PRIMARY KEY NOT NULL,
  name TEXT NOT NULL,
  icon TEXT NOT NULL DEFAULT 'folder',
  description TEXT,
  default_provider_id TEXT,
  default_model TEXT,
  system_instruction TEXT,
  enabled_context_sources_json TEXT NOT NULL DEFAULT '["selected_text","clipboard"]',
  is_default INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO workspaces (id, name, icon, description, is_default)
VALUES
  ('general', 'General', 'home', 'General purpose conversations', 1),
  ('programming', 'Programming', 'code', 'Code, debugging, and technical discussions', 0),
  ('writing', 'Writing', 'pen-line', 'Writing assistance and editing', 0),
  ('research', 'Research', 'search', 'Research and information gathering', 0);

-- Conversations
CREATE TABLE IF NOT EXISTS conversations (
  id TEXT PRIMARY KEY NOT NULL,
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE SET NULL,
  title TEXT NOT NULL DEFAULT 'New Conversation',
  provider_id TEXT,
  model TEXT,
  is_pinned INTEGER NOT NULL DEFAULT 0,
  is_archived INTEGER NOT NULL DEFAULT 0,
  message_count INTEGER NOT NULL DEFAULT 0,
  last_message_at TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_conversations_workspace ON conversations(workspace_id);
CREATE INDEX IF NOT EXISTS idx_conversations_updated ON conversations(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_conversations_pinned ON conversations(is_pinned, updated_at DESC);

-- Messages
CREATE TABLE IF NOT EXISTS messages (
  id TEXT PRIMARY KEY NOT NULL,
  conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
  content TEXT NOT NULL,
  provider_id TEXT,
  model TEXT,
  status TEXT NOT NULL DEFAULT 'completed' CHECK (status IN ('pending', 'streaming', 'completed', 'error', 'cancelled')),
  error_code TEXT,
  error_message TEXT,
  token_count_input INTEGER,
  token_count_output INTEGER,
  parent_message_id TEXT REFERENCES messages(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_messages_conversation ON messages(conversation_id, created_at);

-- Message attachments
CREATE TABLE IF NOT EXISTS message_attachments (
  id TEXT PRIMARY KEY NOT NULL,
  message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  attachment_type TEXT NOT NULL CHECK (attachment_type IN ('image', 'file', 'screenshot', 'ocr_text')),
  local_path TEXT,
  managed_path TEXT,
  mime_type TEXT NOT NULL,
  file_size INTEGER,
  file_hash TEXT,
  width INTEGER,
  height INTEGER,
  ocr_status TEXT CHECK (ocr_status IN ('pending', 'processing', 'completed', 'failed', 'skipped')),
  ocr_text TEXT,
  metadata_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_attachments_message ON message_attachments(message_id);

-- Conversation summaries (for context management)
CREATE TABLE IF NOT EXISTS conversation_summaries (
  id TEXT PRIMARY KEY NOT NULL,
  conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  summary TEXT NOT NULL,
  summarized_up_to_message_id TEXT REFERENCES messages(id),
  token_estimate INTEGER,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_summaries_conversation ON conversation_summaries(conversation_id);

-- Built-in and custom actions
CREATE TABLE IF NOT EXISTS actions (
  id TEXT PRIMARY KEY NOT NULL,
  name TEXT NOT NULL,
  icon TEXT NOT NULL DEFAULT 'zap',
  category TEXT NOT NULL DEFAULT 'general',
  prompt_template TEXT NOT NULL,
  input_requirements_json TEXT NOT NULL DEFAULT '["text"]',
  output_format TEXT NOT NULL DEFAULT 'markdown',
  is_enabled INTEGER NOT NULL DEFAULT 1,
  is_custom INTEGER NOT NULL DEFAULT 0,
  sort_order INTEGER NOT NULL DEFAULT 0,
  keyboard_shortcut TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO actions (id, name, icon, category, prompt_template, sort_order) VALUES
  ('explain', 'Explain', 'help-circle', 'general', 'Explain the following in clear, simple terms:\n\n{{input}}', 0),
  ('rewrite', 'Rewrite', 'refresh-cw', 'writing', 'Rewrite the following text, improving clarity and flow while preserving the meaning:\n\n{{input}}', 1),
  ('improve-writing', 'Improve Writing', 'sparkles', 'writing', 'Improve the writing quality of the following text:\n\n{{input}}', 2),
  ('fix-grammar', 'Fix Grammar', 'check-circle', 'writing', 'Fix any grammar, spelling, and punctuation errors in the following text:\n\n{{input}}', 3),
  ('shorten', 'Shorten', 'minimize', 'writing', 'Shorten the following text while keeping the key points:\n\n{{input}}', 4),
  ('expand', 'Expand', 'maximize', 'writing', 'Expand and elaborate on the following text:\n\n{{input}}', 5),
  ('summarize', 'Summarize', 'list', 'general', 'Provide a concise summary of the following:\n\n{{input}}', 6),
  ('translate', 'Translate', 'languages', 'general', 'Translate the following text to English (or if already English, to Spanish):\n\n{{input}}', 7),
  ('debug', 'Debug', 'bug', 'code', 'Debug the following code and identify any issues:\n\n{{input}}', 8),
  ('refactor', 'Refactor', 'code-2', 'code', 'Refactor the following code to improve quality, readability, and maintainability:\n\n{{input}}', 9),
  ('review-code', 'Review Code', 'eye', 'code', 'Review the following code for bugs, security issues, and improvements:\n\n{{input}}', 10),
  ('generate-tests', 'Generate Tests', 'flask-conical', 'code', 'Generate comprehensive unit tests for the following code:\n\n{{input}}', 11),
  ('explain-error', 'Explain Error', 'alert-circle', 'code', 'Explain this error and how to fix it:\n\n{{input}}', 12),
  ('to-json', 'Convert to JSON', 'braces', 'code', 'Convert the following to valid JSON:\n\n{{input}}', 13),
  ('extract-tasks', 'Extract Tasks', 'check-square', 'productivity', 'Extract a list of actionable tasks from the following text:\n\n{{input}}', 14),
  ('commit-message', 'Create Commit Message', 'git-commit', 'code', 'Create a clear, conventional commit message for the following changes:\n\n{{input}}', 15);

-- Workspace-specific action overrides
CREATE TABLE IF NOT EXISTS workspace_actions (
  workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  action_id TEXT NOT NULL REFERENCES actions(id) ON DELETE CASCADE,
  is_enabled INTEGER NOT NULL DEFAULT 1,
  sort_order INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (workspace_id, action_id)
);

-- Context permissions per source
CREATE TABLE IF NOT EXISTS context_permissions (
  source TEXT PRIMARY KEY NOT NULL,
  is_enabled INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO context_permissions (source, is_enabled) VALUES
  ('active_application', 0),
  ('window_title', 0),
  ('selected_text', 0),
  ('clipboard', 0),
  ('screenshots', 0),
  ('files', 0),
  ('microphone', 0),
  ('android_overlay', 0);

-- Full-text search for conversations
CREATE VIRTUAL TABLE IF NOT EXISTS conversations_fts USING fts5(
  id UNINDEXED,
  title,
  content='conversations',
  content_rowid='rowid'
);

-- Full-text search for messages
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
  id UNINDEXED,
  content,
  content='messages',
  content_rowid='rowid'
);

-- Triggers to keep FTS in sync
CREATE TRIGGER IF NOT EXISTS conversations_fts_insert AFTER INSERT ON conversations BEGIN
  INSERT INTO conversations_fts(rowid, id, title) VALUES (new.rowid, new.id, new.title);
END;

CREATE TRIGGER IF NOT EXISTS conversations_fts_update AFTER UPDATE ON conversations BEGIN
  INSERT INTO conversations_fts(conversations_fts, rowid, id, title) VALUES ('delete', old.rowid, old.id, old.title);
  INSERT INTO conversations_fts(rowid, id, title) VALUES (new.rowid, new.id, new.title);
END;

CREATE TRIGGER IF NOT EXISTS conversations_fts_delete AFTER DELETE ON conversations BEGIN
  INSERT INTO conversations_fts(conversations_fts, rowid, id, title) VALUES ('delete', old.rowid, old.id, old.title);
END;
