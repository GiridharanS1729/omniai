import { useEffect, useState } from "react";
import { Check, MessageSquare, Pencil, Plus, Search, Settings, Trash2, X } from "lucide-react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { commands } from "@/lib/tauri/commands";
import { useChatStore } from "@/stores/chat";
import { cn, formatDate, truncate } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import type { Conversation } from "@/types";

const EMPTY_CONVERSATIONS: Conversation[] = [];

interface SidebarProps {
  view: "chat" | "settings";
  onViewChange: (v: "chat" | "settings") => void;
}

export function Sidebar({ view, onViewChange }: SidebarProps) {
  const queryClient = useQueryClient();
  const [editingId, setEditingId] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const { activeConversationId, setActiveConversation, setConversations, removeConversation } =
    useChatStore();

  const { data: conversations = EMPTY_CONVERSATIONS } = useQuery({
    queryKey: ["conversations"],
    queryFn: () => commands.listConversations({}),
  });

  useEffect(() => {
    setConversations(conversations);
  }, [conversations, setConversations]);

  const createConv = useMutation({
    mutationFn: () => commands.createConversation({}),
    onSuccess: (conv) => {
      queryClient.invalidateQueries({ queryKey: ["conversations"] });
      setActiveConversation(conv.id);
      if (view !== "chat") onViewChange("chat");
    },
  });

  const renameConv = useMutation({
    mutationFn: ({ id, title }: { id: string; title: string }) =>
      commands.renameConversation(id, title),
    onSuccess: () => {
      setEditingId(null);
      queryClient.invalidateQueries({ queryKey: ["conversations"] });
    },
  });

  const deleteConv = useMutation({
    mutationFn: (id: string) => commands.deleteConversation(id),
    onSuccess: (_, id) => {
      removeConversation(id);
      queryClient.invalidateQueries({ queryKey: ["conversations"] });
    },
  });

  function saveTitle(id: string) {
    const nextTitle = title.trim();
    if (nextTitle) renameConv.mutate({ id, title: nextTitle });
  }

  return (
    <aside className="w-[220px] flex-shrink-0 flex flex-col h-full bg-surface-1 border-r border-border">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-3 border-b border-border drag">
        <span className="text-sm font-semibold text-foreground no-drag">OmniAI</span>
        <Button
          variant="ghost"
          size="icon"
          className="h-6 w-6 no-drag"
          onClick={() => createConv.mutate()}
          title="New conversation"
        >
          <Plus className="h-3.5 w-3.5" />
        </Button>
      </div>

      {/* Conversation list */}
      <div className="flex-1 overflow-y-auto py-1">
        {conversations.length === 0 ? (
          <div className="px-3 py-8 text-center text-xs text-muted-foreground">
            No conversations yet.
            <br />
            Click + to start one.
          </div>
        ) : (
          conversations.map((conv) => (
            <div
              key={conv.id}
              className={cn(
                "group flex items-center gap-1 px-2 py-1.5 text-xs rounded-sm mx-1 my-0.5 transition-colors",
                activeConversationId === conv.id
                  ? "bg-accent text-accent-foreground"
                  : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
              )}
            >
              {editingId === conv.id ? (
                <>
                  <input
                    autoFocus
                    value={title}
                    onChange={(event) => setTitle(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") saveTitle(conv.id);
                      if (event.key === "Escape") setEditingId(null);
                    }}
                    className="min-w-0 flex-1 rounded bg-background px-1.5 py-1 text-xs text-foreground outline-none"
                  />
                  <button
                    onClick={() => saveTitle(conv.id)}
                    className="p-1 hover:text-foreground"
                    title="Save title"
                  >
                    <Check className="h-3 w-3" />
                  </button>
                  <button
                    onClick={() => setEditingId(null)}
                    className="p-1 hover:text-foreground"
                    title="Cancel"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </>
              ) : (
                <>
                  <button
                    onClick={() => {
                      setActiveConversation(conv.id);
                      if (view !== "chat") onViewChange("chat");
                    }}
                    className="min-w-0 flex-1 text-left"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate font-medium">{truncate(conv.title, 28)}</span>
                      {conv.lastMessageAt && (
                        <span className="text-[10px] text-muted-foreground/60 flex-shrink-0 group-hover:hidden">
                          {formatDate(conv.lastMessageAt)}
                        </span>
                      )}
                    </div>
                  </button>
                  <button
                    onClick={() => {
                      setEditingId(conv.id);
                      setTitle(conv.title);
                    }}
                    className="hidden p-1 group-hover:block hover:text-foreground"
                    title="Rename conversation"
                  >
                    <Pencil className="h-3 w-3" />
                  </button>
                  <button
                    onClick={() => {
                      if (window.confirm("Delete this conversation?")) deleteConv.mutate(conv.id);
                    }}
                    className="hidden p-1 group-hover:block hover:text-destructive"
                    title="Delete conversation"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </>
              )}
            </div>
          ))
        )}
      </div>

      {/* Nav icons */}
      <div className="border-t border-border px-2 py-2 flex items-center gap-1">
        <Button
          variant={view === "chat" ? "secondary" : "ghost"}
          size="icon"
          className="h-7 w-7"
          onClick={() => onViewChange("chat")}
          title="Chat"
        >
          <MessageSquare className="h-3.5 w-3.5" />
        </Button>
        <Button
          variant={view === "settings" ? "secondary" : "ghost"}
          size="icon"
          className="h-7 w-7"
          onClick={() => onViewChange("settings")}
          title="Settings"
        >
          <Settings className="h-3.5 w-3.5" />
        </Button>
        <div className="flex-1" />
        <Search className="h-3.5 w-3.5 text-muted-foreground" />
      </div>
    </aside>
  );
}
