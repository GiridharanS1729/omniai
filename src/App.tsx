import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { useQueryClient } from "@tanstack/react-query";
import { Toaster } from "@/components/ui/toaster";
import { useSettingsStore } from "@/stores/settings";
import { useChatStore } from "@/stores/chat";
import type { ChatStreamEvent } from "@/types";
import { MainWindow } from "@/features/main/MainWindow";
import { OnboardingFlow } from "@/features/onboarding/OnboardingFlow";

export default function App() {
  const queryClient = useQueryClient();
  const completedOnboarding = useSettingsStore((s) => s.completedOnboarding);
  const handleStreamEvent = useChatStore((s) => s.handleStreamEvent);

  // Subscribe to streaming events from Rust
  useEffect(() => {
    const unlisten = listen<ChatStreamEvent>("chat-stream", (event) => {
      handleStreamEvent(event.payload);
      if (
        event.payload.type === "completed" ||
        event.payload.type === "cancelled" ||
        event.payload.type === "error"
      ) {
        queryClient.invalidateQueries({ queryKey: ["messages"] });
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [handleStreamEvent, queryClient]);

  return (
    <div className="h-screen w-screen overflow-hidden">
      {completedOnboarding ? <MainWindow /> : <OnboardingFlow />}
      <Toaster />
    </div>
  );
}
