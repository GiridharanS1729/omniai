import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { useQueryClient } from "@tanstack/react-query";
import { commands } from "@/lib/tauri/commands";
import { useChatStore } from "@/stores/chat";
import { useSettingsStore } from "@/stores/settings";
import { Sidebar } from "./Sidebar";
import { ChatArea } from "@/features/chat/ChatArea";
import { SettingsPanel } from "@/features/settings/SettingsPanel";

type View = "chat" | "settings";

export function MainWindow() {
  const [view, setView] = useState<View>("chat");
  const initialized = useRef(false);
  const queryClient = useQueryClient();
  const setActiveConversation = useChatStore((state) => state.setActiveConversation);
  const openNewChatOnActivate = useSettingsStore((state) => state.openNewChatOnActivate);

  const createNewChat = useCallback(async () => {
    const conversation = await commands.createConversation({});
    setActiveConversation(conversation.id);
    queryClient.invalidateQueries({ queryKey: ["conversations"] });
  }, [queryClient, setActiveConversation]);

  useEffect(() => {
    if (getCurrentWebviewWindow().label !== "main" || initialized.current) return;
    initialized.current = true;
    setView("chat");
    if (openNewChatOnActivate) void createNewChat();
  }, [createNewChat, openNewChatOnActivate]);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background">
      <Sidebar view={view} onViewChange={setView} />
      <main className="flex-1 min-w-0">
        {view === "chat" ? <ChatArea /> : <SettingsPanel />}
      </main>
    </div>
  );
}
