-- Clipboard history (encrypted at rest via AES-GCM in Rust before storing)
CREATE TABLE IF NOT EXISTS clipboard_items (
  id TEXT PRIMARY KEY NOT NULL,
  -- Content is stored encrypted (base64 AES-GCM ciphertext). Never plaintext.
  encrypted_content TEXT NOT NULL,
  -- Nonce used for this item's encryption (base64)
  nonce TEXT NOT NULL,
  content_type TEXT NOT NULL DEFAULT 'text' CHECK (content_type IN ('text', 'url', 'code', 'json', 'email', 'log', 'otp_filtered')),
  content_hash TEXT NOT NULL,
  preview TEXT NOT NULL DEFAULT '',
  source_application TEXT,
  is_pinned INTEGER NOT NULL DEFAULT 0,
  char_count INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  expires_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_clipboard_created ON clipboard_items(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_clipboard_pinned ON clipboard_items(is_pinned, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_clipboard_hash ON clipboard_items(content_hash);

-- Recent context items shown as chips in the composer
CREATE TABLE IF NOT EXISTS recent_context (
  id TEXT PRIMARY KEY NOT NULL,
  context_type TEXT NOT NULL CHECK (context_type IN ('selected_text', 'clipboard', 'image', 'file', 'application')),
  title TEXT NOT NULL,
  preview TEXT,
  metadata_json TEXT NOT NULL DEFAULT '{}',
  conversation_id TEXT REFERENCES conversations(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_recent_context_created ON recent_context(created_at DESC);
