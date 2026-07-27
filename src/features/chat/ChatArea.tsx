import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { commands } from "@/lib/tauri/commands";
import { useChatStore } from "@/stores/chat";
import { MessageList } from "./MessageList";
import { Composer } from "./Composer";
import { ModelSelector } from "./ModelSelector";
import type { Message } from "@/types";

const EMPTY_MESSAGES: Message[] = [];

export function ChatArea() {
  const { activeConversationId, setMessages, stream } = useChatStore();

  const { data: messages = EMPTY_MESSAGES } = useQuery({
    queryKey: ["messages", activeConversationId],
    queryFn: () =>
      activeConversationId ? commands.getMessages(activeConversationId) : Promise.resolve([]),
    enabled: !!activeConversationId,
  });

  useEffect(() => {
    if (activeConversationId) {
      setMessages(activeConversationId, messages);
    }
  }, [messages, activeConversationId, setMessages]);

  if (!activeConversationId) {
    return (
      <div className="flex h-full items-center justify-center">
        <div className="text-center space-y-2">
          <p className="text-muted-foreground text-sm">No conversation selected</p>
          <p className="text-muted-foreground/60 text-xs">
            Select a conversation from the sidebar or create a new one.
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <ModelSelector conversationId={activeConversationId} />
      <MessageList
        conversationId={activeConversationId}
        isStreaming={stream.isStreaming}
      />
      <Composer conversationId={activeConversationId} />
    </div>
  );
}
