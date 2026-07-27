import { invoke } from "@tauri-apps/api/core";
import type {
  Conversation,
  Message,
  ProviderCapabilities,
  ProviderConfiguration,
  ProviderModel,
  PublicError,
  ValidationResult,
} from "@/types";

// ---- Helper ----

function wrapInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args);
}

// ---- Security ----

export const commands = {
  // Provider key management
  hasProviderKey: (providerId: string) =>
    wrapInvoke<boolean>("has_provider_key", { providerId }),

  getMaskedProviderKey: (providerId: string) =>
    wrapInvoke<string | null>("get_masked_provider_key", { providerId }),

  setProviderKey: (providerId: string, key: string) =>
    wrapInvoke<void>("set_provider_key", { providerId, key }),

  deleteProviderKey: (providerId: string) =>
    wrapInvoke<void>("delete_provider_key", { providerId }),

  // Provider management
  listProviders: () =>
    wrapInvoke<ProviderConfiguration[]>("list_providers"),

  getProvider: (id: string) =>
    wrapInvoke<ProviderConfiguration | null>("get_provider", { id }),

  saveProvider: (params: {
    providerType: string;
    displayName: string;
    baseUrl?: string;
    selectedModel?: string;
    options?: Record<string, unknown>;
  }) => wrapInvoke<ProviderConfiguration>("save_provider", params),

  validateProvider: (providerId: string) =>
    wrapInvoke<ValidationResult>("validate_provider", { providerId }),

  listProviderModels: (providerId: string) =>
    wrapInvoke<ProviderModel[]>("list_provider_models", { providerId }),

  getProviderCapabilities: (providerType: string) =>
    wrapInvoke<ProviderCapabilities | null>("get_provider_capabilities", { providerType }),

  markProviderValidated: (providerId: string) =>
    wrapInvoke<void>("mark_provider_validated", { providerId }),

  deleteProvider: (providerId: string) =>
    wrapInvoke<void>("delete_provider", { providerId }),

  // Conversations
  createConversation: (params: {
    workspaceId?: string;
    providerId?: string;
    model?: string;
  }) => wrapInvoke<Conversation>("create_conversation", params),

  listConversations: (params: {
    workspaceId?: string;
    limit?: number;
    offset?: number;
  }) => wrapInvoke<Conversation[]>("list_conversations", params),

  getConversation: (id: string) =>
    wrapInvoke<Conversation | null>("get_conversation", { id }),

  renameConversation: (id: string, title: string) =>
    wrapInvoke<void>("rename_conversation", { id, title }),

  deleteConversation: (id: string) =>
    wrapInvoke<void>("delete_conversation", { id }),

  searchConversations: (query: string) =>
    wrapInvoke<Conversation[]>("search_conversations", { query }),

  // Messages
  getMessages: (conversationId: string) =>
    wrapInvoke<Message[]>("get_messages", { conversationId }),

  updateMessage: (id: string, content: string) =>
    wrapInvoke<void>("update_message", { id, content }),

  deleteMessage: (id: string) =>
    wrapInvoke<void>("delete_message", { id }),

  sendMessage: (params: {
    conversationId: string;
    content: string;
    providerId?: string;
    model?: string;
  }) => wrapInvoke<string>("send_message", params),

  cancelRequest: (requestId: string) =>
    wrapInvoke<boolean>("cancel_request", { requestId }),

  // Settings
  getSetting: (key: string) =>
    wrapInvoke<string | null>("get_setting", { key }),

  setSetting: (key: string, value: string) =>
    wrapInvoke<void>("set_setting", { key, value }),

  // Platform
  showOverlay: () => wrapInvoke<void>("show_overlay"),
  hideOverlay: () => wrapInvoke<void>("hide_overlay"),
  toggleOverlay: () => wrapInvoke<void>("toggle_overlay"),
  showMainWindow: () => wrapInvoke<void>("show_main_window"),
  getPlatform: () => wrapInvoke<string>("get_platform"),
} as const;

// Re-export typed PublicError for error handling
export type { PublicError };
