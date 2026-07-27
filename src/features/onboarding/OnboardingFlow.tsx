import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CheckCircle, ArrowRight, Key, Bot, Zap } from "lucide-react";
import { commands } from "@/lib/tauri/commands";
import { useSettingsStore } from "@/stores/settings";
import { useChatStore } from "@/stores/chat";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { toast } from "@/hooks/use-toast";
import { cn } from "@/lib/utils";

type Step = "welcome" | "provider" | "api-key" | "done";

const PROVIDERS = [
  { type: "gemini", label: "Google Gemini", description: "Gemini 2.0 / 2.5 models", placeholder: "AIza..." },
  { type: "openai", label: "OpenAI", description: "GPT-4o and GPT-4 models", placeholder: "sk-..." },
  { type: "anthropic", label: "Anthropic Claude", description: "Claude 4.x models", placeholder: "sk-ant-..." },
  { type: "ollama", label: "Ollama (Local)", description: "Local models, no API key needed", placeholder: null },
];

export function OnboardingFlow() {
  const [step, setStep] = useState<Step>("welcome");
  const [selectedProvider, setSelectedProvider] = useState<string | null>(null);
  const [apiKey, setApiKey] = useState("");
  const queryClient = useQueryClient();
  const { completeOnboarding, setDefaultProvider } = useSettingsStore();
  const setActiveConversation = useChatStore((s) => s.setActiveConversation);

  const setupProvider = useMutation({
    mutationFn: async () => {
      if (!selectedProvider) return;
      const info = PROVIDERS.find((p) => p.type === selectedProvider)!;

      const provider = await commands.saveProvider({
        providerType: selectedProvider,
        displayName: info.label,
      });

      if (apiKey.trim() && selectedProvider !== "ollama") {
        await commands.setProviderKey(provider.id, apiKey.trim());
        await commands.markProviderValidated(provider.id);
      }

      setDefaultProvider(provider.id);
      return provider;
    },
    onSuccess: () => {
      setApiKey("");
      queryClient.invalidateQueries({ queryKey: ["providers"] });
      setStep("done");
    },
    onError: (e: unknown) =>
      toast({ variant: "destructive", title: "Setup failed", description: String(e) }),
  });

  const startChatting = useMutation({
    mutationFn: () =>
      commands.createConversation({ providerId: setupProvider.data?.id }),
    onSuccess: (conversation) => {
      setActiveConversation(conversation.id);
      queryClient.invalidateQueries({ queryKey: ["conversations"] });
      completeOnboarding();
    },
    onError: (e: unknown) =>
      toast({ variant: "destructive", title: "Unable to start chat", description: String(e) }),
  });

  const selectedInfo = PROVIDERS.find((p) => p.type === selectedProvider);

  return (
    <div className="flex h-screen items-center justify-center bg-background">
      <div className="w-full max-w-sm px-4">
        {step === "welcome" && (
          <WelcomeStep onNext={() => setStep("provider")} />
        )}

        {step === "provider" && (
          <div className="space-y-4 animate-fade-in">
            <div className="text-center space-y-1">
              <Bot className="h-8 w-8 mx-auto text-primary" />
              <h2 className="text-lg font-semibold">Choose a provider</h2>
              <p className="text-xs text-muted-foreground">You can add more later in Settings.</p>
            </div>
            <div className="space-y-2">
              {PROVIDERS.map((p) => (
                <button
                  key={p.type}
                  onClick={() => setSelectedProvider(p.type)}
                  className={cn(
                    "w-full text-left border rounded-lg px-3 py-2.5 transition-colors",
                    selectedProvider === p.type
                      ? "border-primary bg-primary/10"
                      : "border-border hover:bg-accent/50"
                  )}
                >
                  <div className="text-sm font-medium">{p.label}</div>
                  <div className="text-xs text-muted-foreground">{p.description}</div>
                </button>
              ))}
            </div>
            <Button
              className="w-full"
              disabled={!selectedProvider}
              onClick={() => {
                if (selectedProvider === "ollama") {
                  setupProvider.mutate();
                } else {
                  setStep("api-key");
                }
              }}
            >
              Continue <ArrowRight className="ml-2 h-3.5 w-3.5" />
            </Button>
          </div>
        )}

        {step === "api-key" && selectedInfo && (
          <div className="space-y-4 animate-fade-in">
            <div className="text-center space-y-1">
              <Key className="h-8 w-8 mx-auto text-primary" />
              <h2 className="text-lg font-semibold">Add your API key</h2>
              <p className="text-xs text-muted-foreground">
                Stored securely in the OS keychain. Never leaves your device.
              </p>
            </div>
            <div className="space-y-2">
              <Label className="text-xs">{selectedInfo.label} API Key</Label>
              <Input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && apiKey.trim() && !setupProvider.isPending) {
                    setupProvider.mutate();
                  }
                }}
                placeholder={selectedInfo.placeholder ?? ""}
                className="font-mono text-xs"
                autoFocus
              />
            </div>
            <Button
              className="w-full"
              disabled={!apiKey.trim() || setupProvider.isPending}
              onClick={() => setupProvider.mutate()}
            >
              {setupProvider.isPending ? "Saving…" : "Save & Continue"}
            </Button>
            <Button
              variant="ghost"
              className="w-full text-xs"
              onClick={() => setStep("provider")}
            >
              Back
            </Button>
          </div>
        )}

        {step === "done" && (
          <div className="space-y-4 text-center animate-fade-in">
            <CheckCircle className="h-10 w-10 mx-auto text-green-500" />
            <h2 className="text-lg font-semibold">You're all set!</h2>
            <p className="text-xs text-muted-foreground">
              OmniAI is ready. You can change settings anytime in the sidebar.
            </p>
            <Button
              className="w-full"
              disabled={startChatting.isPending}
              onClick={() => startChatting.mutate()}
            >
              {startChatting.isPending ? "Starting…" : "Start chatting"}
              <Zap className="ml-2 h-3.5 w-3.5" />
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}

function WelcomeStep({ onNext }: { onNext: () => void }) {
  return (
    <div className="space-y-6 text-center animate-fade-in">
      <div className="space-y-2">
        <div className="h-16 w-16 mx-auto rounded-2xl bg-primary/20 flex items-center justify-center">
          <Bot className="h-8 w-8 text-primary" />
        </div>
        <h1 className="text-2xl font-bold">Welcome to OmniAI</h1>
        <p className="text-sm text-muted-foreground">
          A privacy-first AI assistant. Your data stays on your device.
        </p>
      </div>
      <div className="space-y-2 text-left text-xs text-muted-foreground">
        {[
          "Multiple AI providers — Gemini, OpenAI, Claude, Ollama",
          "API keys stored in your OS keychain",
          "Fully local, no telemetry",
        ].map((item) => (
          <div key={item} className="flex items-center gap-2">
            <CheckCircle className="h-3.5 w-3.5 text-green-500 flex-shrink-0" />
            <span>{item}</span>
          </div>
        ))}
      </div>
      <Button className="w-full" onClick={onNext}>
        Get started <ArrowRight className="ml-2 h-3.5 w-3.5" />
      </Button>
    </div>
  );
}
