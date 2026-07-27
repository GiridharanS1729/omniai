import { create } from "zustand";
import type { Conversation, Message, ChatStreamEvent, PublicError } from "@/types";

interface StreamState {
  requestId: string | null;
  isStreaming: boolean;
  pendingMessageId: string | null;
  bufferedText: string;
}

interface ChatState {
  // Active conversation
  activeConversationId: string | null;
  conversations: Conversation[];
  messages: Record<string, Message[]>;
  stream: StreamState;

  // Actions
  setActiveConversation: (id: string | null) => void;
  setConversations: (convs: Conversation[]) => void;
  addConversation: (conv: Conversation) => void;
  removeConversation: (id: string) => void;
  updateConversation: (id: string, patch: Partial<Conversation>) => void;
  setMessages: (conversationId: string, msgs: Message[]) => void;
  appendMessage: (conversationId: string, msg: Message) => void;
  updateMessage: (conversationId: string, msgId: string, patch: Partial<Message>) => void;

  // Stream management
  handleStreamEvent: (event: ChatStreamEvent) => void;
  clearStream: () => void;
}

const EMPTY_STREAM: StreamState = {
  requestId: null,
  isStreaming: false,
  pendingMessageId: null,
  bufferedText: "",
};

export const useChatStore = create<ChatState>()((set, get) => ({
  activeConversationId: null,
  conversations: [],
  messages: {},
  stream: EMPTY_STREAM,

  setActiveConversation: (id) => set({ activeConversationId: id }),

  setConversations: (convs) => set({ conversations: convs }),

  addConversation: (conv) =>
    set((s) => ({ conversations: [conv, ...s.conversations] })),

  removeConversation: (id) =>
    set((s) => ({
      conversations: s.conversations.filter((c) => c.id !== id),
      activeConversationId: s.activeConversationId === id ? null : s.activeConversationId,
    })),

  updateConversation: (id, patch) =>
    set((s) => ({
      conversations: s.conversations.map((c) => (c.id === id ? { ...c, ...patch } : c)),
    })),

  setMessages: (conversationId, msgs) =>
    set((s) => ({ messages: { ...s.messages, [conversationId]: msgs } })),

  appendMessage: (conversationId, msg) =>
    set((s) => ({
      messages: {
        ...s.messages,
        [conversationId]: [...(s.messages[conversationId] ?? []), msg],
      },
    })),

  updateMessage: (conversationId, msgId, patch) =>
    set((s) => ({
      messages: {
        ...s.messages,
        [conversationId]: (s.messages[conversationId] ?? []).map((m) =>
          m.id === msgId ? { ...m, ...patch } : m
        ),
      },
    })),

  handleStreamEvent: (event) => {
    const { updateMessage, activeConversationId } = get();
    const convId = activeConversationId ?? "";

    switch (event.type) {
      case "started":
        set((s) => ({
          stream: {
            ...s.stream,
            requestId: event.requestId,
            isStreaming: true,
            bufferedText: "",
          },
        }));
        break;

      case "delta":
        if (get().stream.requestId !== event.requestId) break;
        set((s) => ({
          stream: { ...s.stream, bufferedText: s.stream.bufferedText + event.text },
        }));
        // Update the pending assistant message content live
        if (get().stream.pendingMessageId && convId) {
          const msgId = get().stream.pendingMessageId!;
          const currentContent = get().messages[convId]?.find((m) => m.id === msgId)?.content ?? "";
          updateMessage(convId, msgId, {
            content: currentContent + event.text,
            status: "streaming",
          });
        }
        break;

      case "completed":
        if (get().stream.requestId !== event.requestId) break;
        if (event.messageId && convId) {
          updateMessage(convId, event.messageId, { status: "complete" });
        }
        set({ stream: EMPTY_STREAM });
        break;

      case "cancelled":
        if (get().stream.requestId !== event.requestId) break;
        if (get().stream.pendingMessageId && convId) {
          updateMessage(convId, get().stream.pendingMessageId!, { status: "cancelled" });
        }
        set({ stream: EMPTY_STREAM });
        break;

      case "error": {
        if (get().stream.requestId !== event.requestId) break;
        const err = event.error as PublicError;
        if (get().stream.pendingMessageId && convId) {
          updateMessage(convId, get().stream.pendingMessageId!, {
            status: "error",
            errorCode: err.code,
            errorMessage: err.message,
          });
        }
        set({ stream: EMPTY_STREAM });
        break;
      }
    }
  },

  clearStream: () => set({ stream: EMPTY_STREAM }),
}));
