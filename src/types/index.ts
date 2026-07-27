// ---- Error ----

export interface PublicError {
  code: string;
  title: string;
  message: string;
  retryable: boolean;
  suggestedAction?: string;
}

// ---- Provider ----

export interface ProviderConfiguration {
  id: string;
  providerType: string;
  displayName: string;
  isEnabled: boolean;
  hasApiKey: boolean;
  baseUrl?: string;
  selectedModel?: string;
  createdAt: string;
  updatedAt: string;
}

export interface ProviderModel {
  id: string;
  displayName: string;
  contextWindow?: number;
  isPreview: boolean;
}

export interface ProviderCapabilities {
  textInput: boolean;
  imageInput: boolean;
  documentInput: boolean;
  audioInput: boolean;
  streaming: boolean;
  systemInstructions: boolean;
  toolCalling: boolean;
  modelListing: boolean;
  localProvider: boolean;
  customBaseUrl: boolean;
}

export interface ValidationResult {
  valid: boolean;
  errorMessage?: string;
  availableModels: ProviderModel[];
}

// ---- Workspace ----

export interface Workspace {
  id: string;
  name: string;
  description?: string;
  systemPrompt?: string;
  contextSourcesJson: string;
  createdAt: string;
  updatedAt: string;
}

// ---- Conversation ----

export interface Conversation {
  id: string;
  workspaceId?: string;
  title: string;
  providerId?: string;
  model?: string;
  messageCount: number;
  tokenCount: number;
  isPinned: boolean;
  isArchived: boolean;
  createdAt: string;
  updatedAt: string;
  lastMessageAt?: string;
}

// ---- Message ----

export type MessageRole = "user" | "assistant" | "system";
export type MessageStatus = "pending" | "streaming" | "complete" | "error" | "cancelled";

export interface Message {
  id: string;
  conversationId: string;
  role: MessageRole;
  content: string;
  status: MessageStatus;
  providerId?: string;
  model?: string;
  errorCode?: string;
  errorMessage?: string;
  inputTokens?: number;
  outputTokens?: number;
  createdAt: string;
  updatedAt: string;
}

// ---- Streaming ----

export type ChatStreamEvent =
  | { type: "started"; requestId: string }
  | { type: "delta"; requestId: string; text: string }
  | { type: "metadata"; requestId: string; model?: string; inputTokens?: number; outputTokens?: number; finishReason?: string }
  | { type: "completed"; requestId: string; messageId: string }
  | { type: "cancelled"; requestId: string }
  | { type: "error"; requestId: string; error: PublicError };

// ---- Settings ----

export interface AppSettings {
  theme: "dark" | "light" | "system";
  defaultProviderId?: string;
  defaultModel?: string;
  sendOnEnter: boolean;
  showTokenCounts: boolean;
  openNewChatOnActivate: boolean;
  overlayShortcut: string;
  fontSize: "sm" | "md" | "lg";
  completedOnboarding: boolean;
}

export const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  sendOnEnter: true,
  showTokenCounts: false,
  openNewChatOnActivate: true,
  overlayShortcut: "Alt+Space",
  fontSize: "md",
  completedOnboarding: false,
};

// ---- Onboarding ----

export type OnboardingStep =
  | "welcome"
  | "provider-select"
  | "api-key"
  | "model-select"
  | "shortcut"
  | "complete";
