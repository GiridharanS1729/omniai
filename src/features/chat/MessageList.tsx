import { useEffect, useRef, useState } from "react";
import { Check, Pencil, Trash2, X } from "lucide-react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { commands } from "@/lib/tauri/commands";
import { useChatStore } from "@/stores/chat";
import { StreamingMessage } from "./StreamingMessage";
import { cn } from "@/lib/utils";
import type { Message } from "@/types";

const EMPTY_MESSAGES: Message[] = [];

interface MessageListProps {
  conversationId: string;
  isStreaming: boolean;
}

export function MessageList({ conversationId, isStreaming }: MessageListProps) {
  const messages = useChatStore((s) => s.messages[conversationId] ?? EMPTY_MESSAGES);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [content, setContent] = useState("");
  const queryClient = useQueryClient();
  const bottomRef = useRef<HTMLDivElement>(null);

  const updateMessage = useMutation({
    mutationFn: ({ id, content }: { id: string; content: string }) =>
      commands.updateMessage(id, content),
    onSuccess: () => {
      setEditingId(null);
      queryClient.invalidateQueries({ queryKey: ["messages", conversationId] });
    },
  });

  const deleteMessage = useMutation({
    mutationFn: (id: string) => commands.deleteMessage(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["messages", conversationId] });
      queryClient.invalidateQueries({ queryKey: ["conversations"] });
    },
  });

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length, isStreaming]);

  if (messages.length === 0 && !isStreaming) {
    return (
      <div className="flex-1 flex items-center justify-center">
        <p className="text-muted-foreground/60 text-sm">Start the conversation below.</p>
      </div>
    );
  }

  return (
    <div className="flex-1 overflow-y-auto px-4 py-4 space-y-4 selectable">
      {messages.map((msg) => (
        <MessageBubble
          key={msg.id}
          message={msg}
          editing={editingId === msg.id}
          content={content}
          disabled={isStreaming}
          onContentChange={setContent}
          onEdit={() => {
            setEditingId(msg.id);
            setContent(msg.content);
          }}
          onSave={() => {
            const nextContent = content.trim();
            if (nextContent) updateMessage.mutate({ id: msg.id, content: nextContent });
          }}
          onCancel={() => setEditingId(null)}
          onDelete={() => {
            if (window.confirm("Delete this message?")) deleteMessage.mutate(msg.id);
          }}
        />
      ))}
      {isStreaming && (
        <div className="flex items-start gap-3">
          <div className="h-6 w-6 rounded-full bg-primary/20 flex-shrink-0 flex items-center justify-center text-[10px] font-bold text-primary">
            AI
          </div>
          <div className="animate-pulse text-muted-foreground text-sm">Thinking…</div>
        </div>
      )}
      <div ref={bottomRef} />
    </div>
  );
}

function MessageBubble({
  message,
  editing,
  content,
  disabled,
  onContentChange,
  onEdit,
  onSave,
  onCancel,
  onDelete,
}: {
  message: Message;
  editing: boolean;
  content: string;
  disabled: boolean;
  onContentChange: (content: string) => void;
  onEdit: () => void;
  onSave: () => void;
  onCancel: () => void;
  onDelete: () => void;
}) {
  const isUser = message.role === "user";

  return (
    <div className={cn("group flex items-start gap-3", isUser && "flex-row-reverse")}>
      <div
        className={cn(
          "h-6 w-6 rounded-full flex-shrink-0 flex items-center justify-center text-[10px] font-bold",
          isUser ? "bg-secondary text-secondary-foreground" : "bg-primary/20 text-primary"
        )}
      >
        {isUser ? "U" : "AI"}
      </div>

      <div className={cn("max-w-[75%] space-y-1", isUser && "items-end flex flex-col")}>
        <div
          className={cn(
            "rounded-lg px-3 py-2 text-sm min-w-[80px]",
            isUser
              ? "bg-primary text-primary-foreground"
              : "bg-surface-2 text-foreground",
            message.status === "streaming" && "animate-pulse"
          )}
        >
          {editing ? (
            <textarea
              autoFocus
              value={content}
              onChange={(event) => onContentChange(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") onCancel();
                if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) onSave();
              }}
              rows={Math.min(8, Math.max(2, content.split("\n").length))}
              className="w-[360px] max-w-full resize-y rounded bg-background/80 px-2 py-1.5 text-sm text-foreground outline-none"
            />
          ) : message.status === "error" ? (
            <div className="space-y-1">
              <p className="text-destructive text-xs font-medium">{message.errorCode}</p>
              <p className="text-xs">{message.errorMessage ?? "An error occurred."}</p>
            </div>
          ) : message.status === "cancelled" ? (
            <span className="text-muted-foreground italic text-xs">Cancelled</span>
          ) : message.content ? (
            <StreamingMessage content={message.content} />
          ) : (
            <span className="text-muted-foreground/60 text-xs">…</span>
          )}
        </div>
        <div className={cn("flex gap-1", !editing && "invisible group-hover:visible")}>
          {editing ? (
            <>
              <button onClick={onSave} className="p-1 text-muted-foreground hover:text-foreground" title="Save message">
                <Check className="h-3 w-3" />
              </button>
              <button onClick={onCancel} className="p-1 text-muted-foreground hover:text-foreground" title="Cancel">
                <X className="h-3 w-3" />
              </button>
            </>
          ) : (
            <>
              <button
                onClick={onEdit}
                disabled={disabled}
                className="p-1 text-muted-foreground hover:text-foreground disabled:opacity-40"
                title="Edit message"
              >
                <Pencil className="h-3 w-3" />
              </button>
              <button
                onClick={onDelete}
                disabled={disabled}
                className="p-1 text-muted-foreground hover:text-destructive disabled:opacity-40"
                title="Delete message"
              >
                <Trash2 className="h-3 w-3" />
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
