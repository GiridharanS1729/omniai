import { useState, useRef, KeyboardEvent } from "react";
import { Send, Square } from "lucide-react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { commands } from "@/lib/tauri/commands";
import { useChatStore } from "@/stores/chat";
import { useSettingsStore } from "@/stores/settings";
import { toast } from "@/hooks/use-toast";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

interface ComposerProps {
  conversationId: string;
}

export function Composer({ conversationId }: ComposerProps) {
  const [text, setText] = useState("");
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const queryClient = useQueryClient();
  const { stream } = useChatStore();
  const { sendOnEnter, defaultProviderId, defaultModel } = useSettingsStore();

  const send = useMutation({
    mutationFn: async (content: string) => {
      const requestId = await commands.sendMessage({
        conversationId,
        content,
        providerId: defaultProviderId,
        model: defaultModel,
      });
      return requestId;
    },
    onSuccess: (_requestId) => {
      queryClient.invalidateQueries({ queryKey: ["messages", conversationId] });
    },
    onError: (err: unknown) => {
      const msg = err instanceof Error ? err.message : String(err);
      toast({ variant: "destructive", title: "Send failed", description: msg });
    },
  });

  const cancel = useMutation({
    mutationFn: (requestId: string) => commands.cancelRequest(requestId),
  });

  function handleSend() {
    const content = text.trim();
    if (!content || stream.isStreaming) return;
    setText("");
    if (textareaRef.current) {
      textareaRef.current.style.height = "auto";
    }
    send.mutate(content);
  }

  function handleKeyDown(e: KeyboardEvent<HTMLTextAreaElement>) {
    if (sendOnEnter && e.key === "Enter" && !e.shiftKey && !e.metaKey) {
      e.preventDefault();
      handleSend();
    }
  }

  function handleInput() {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
  }

  return (
    <div className="border-t border-border px-4 py-3">
      <div className="flex items-end gap-2 bg-surface-2 rounded-lg px-3 py-2">
        <textarea
          ref={textareaRef}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={handleKeyDown}
          onInput={handleInput}
          placeholder={stream.isStreaming ? "Generating…" : "Message OmniAI…"}
          disabled={stream.isStreaming && !text}
          rows={1}
          className={cn(
            "flex-1 bg-transparent text-sm text-foreground placeholder:text-muted-foreground resize-none outline-none min-h-[24px] max-h-[200px] py-0.5 selectable",
            stream.isStreaming && "opacity-60"
          )}
        />
        {stream.isStreaming ? (
          <Button
            variant="ghost"
            size="icon"
            className="h-7 w-7 flex-shrink-0 text-destructive hover:text-destructive"
            onClick={() => stream.requestId && cancel.mutate(stream.requestId)}
            title="Cancel"
          >
            <Square className="h-3.5 w-3.5 fill-current" />
          </Button>
        ) : (
          <Button
            variant="ghost"
            size="icon"
            className="h-7 w-7 flex-shrink-0"
            onClick={handleSend}
            disabled={!text.trim()}
            title={sendOnEnter ? "Send (Enter)" : "Send"}
          >
            <Send className="h-3.5 w-3.5" />
          </Button>
        )}
      </div>
      <p className="text-[10px] text-muted-foreground/50 mt-1.5 text-center">
        {sendOnEnter ? "Enter to send · Shift+Enter for newline" : "Ctrl+Enter to send"}
      </p>
    </div>
  );
}
