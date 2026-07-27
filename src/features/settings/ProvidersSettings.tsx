import { useState } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { CheckCircle, AlertCircle, Key, Trash2, Plus, Eye, EyeOff } from "lucide-react";
import { commands } from "@/lib/tauri/commands";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { toast } from "@/hooks/use-toast";
import type { ProviderConfiguration } from "@/types";

const PROVIDER_TYPES = [
  { type: "gemini", label: "Google Gemini", placeholder: "AIza..." },
  { type: "openai", label: "OpenAI", placeholder: "sk-..." },
  { type: "anthropic", label: "Anthropic Claude", placeholder: "sk-ant-..." },
  { type: "ollama", label: "Ollama (Local)", placeholder: null },
] as const;

export function ProvidersSettings() {
  const queryClient = useQueryClient();

  const { data: providers = [] } = useQuery({
    queryKey: ["providers"],
    queryFn: () => commands.listProviders(),
  });

  const addProvider = useMutation({
    mutationFn: (type: string) => {
      const info = PROVIDER_TYPES.find((p) => p.type === type);
      return commands.saveProvider({
        providerType: type,
        displayName: info?.label ?? type,
      });
    },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["providers"] }),
    onError: (e: unknown) =>
      toast({ variant: "destructive", title: "Error", description: String(e) }),
  });

  const configured = new Set(providers.map((p) => p.providerType));

  return (
    <div className="space-y-6 max-w-xl">
      <div>
        <h2 className="text-base font-semibold">AI Providers</h2>
        <p className="text-xs text-muted-foreground mt-0.5">
          API keys are stored securely in the OS keychain and never exposed.
        </p>
      </div>

      {/* Existing providers */}
      <div className="space-y-3">
        {providers.map((p) => (
          <ProviderCard key={p.id} provider={p} />
        ))}
      </div>

      {/* Add provider */}
      <div className="space-y-2">
        <Label className="text-xs text-muted-foreground">Add provider</Label>
        <div className="flex flex-wrap gap-2">
          {PROVIDER_TYPES.filter((pt) => !configured.has(pt.type)).map((pt) => (
            <Button
              key={pt.type}
              variant="outline"
              size="sm"
              onClick={() => addProvider.mutate(pt.type)}
              className="text-xs h-7"
            >
              <Plus className="h-3 w-3 mr-1" />
              {pt.label}
            </Button>
          ))}
        </div>
      </div>
    </div>
  );
}

function ProviderCard({ provider }: { provider: ProviderConfiguration }) {
  const queryClient = useQueryClient();
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [isEditingKey, setIsEditingKey] = useState(!provider.hasApiKey);

  const { data: maskedKey } = useQuery({
    queryKey: ["masked-key", provider.id],
    queryFn: () => commands.getMaskedProviderKey(provider.id),
    enabled: provider.hasApiKey,
  });

  const saveKey = useMutation({
    mutationFn: async () => {
      await commands.setProviderKey(provider.id, apiKeyInput);
      await commands.markProviderValidated(provider.id);
    },
    onSuccess: () => {
      setApiKeyInput("");
      setIsEditingKey(false);
      queryClient.invalidateQueries({ queryKey: ["providers"] });
      queryClient.invalidateQueries({ queryKey: ["masked-key", provider.id] });
      toast({ title: "API key saved", description: "Key stored securely in keychain." });
    },
    onError: (e: unknown) =>
      toast({ variant: "destructive", title: "Failed to save key", description: String(e) }),
  });

  const deleteProvider = useMutation({
    mutationFn: () => commands.deleteProvider(provider.id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["providers"] });
      toast({ title: "Provider removed" });
    },
  });

  const isOllama = provider.providerType === "ollama";

  return (
    <div className="border border-border rounded-lg p-4 space-y-3">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <span className="text-sm font-medium">{provider.displayName}</span>
          {provider.hasApiKey || isOllama ? (
            <CheckCircle className="h-3.5 w-3.5 text-green-500" />
          ) : (
            <AlertCircle className="h-3.5 w-3.5 text-amber-500" />
          )}
        </div>
        <Button
          variant="ghost"
          size="icon"
          className="h-6 w-6 text-muted-foreground hover:text-destructive"
          onClick={() => deleteProvider.mutate()}
        >
          <Trash2 className="h-3 w-3" />
        </Button>
      </div>

      {!isOllama && (
        <div className="space-y-2">
          {provider.hasApiKey && !isEditingKey ? (
            <div className="flex items-center gap-2">
              <Key className="h-3.5 w-3.5 text-muted-foreground" />
              <code className="text-xs text-muted-foreground font-mono">
                {maskedKey ?? "••••••••••••••••"}
              </code>
              <Button
                variant="ghost"
                size="sm"
                className="h-5 text-xs text-muted-foreground"
                onClick={() => setIsEditingKey(true)}
              >
                Update
              </Button>
            </div>
          ) : (
            <div className="space-y-2">
              <Label className="text-xs">API Key</Label>
              <div className="flex items-center gap-2">
                <div className="relative flex-1">
                  <Input
                    type={showKey ? "text" : "password"}
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={
                      PROVIDER_TYPES.find((p) => p.type === provider.providerType)?.placeholder ??
                      "Enter API key"
                    }
                    className="pr-8 text-xs h-7"
                  />
                  <button
                    type="button"
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
                    onClick={() => setShowKey((v) => !v)}
                  >
                    {showKey ? <EyeOff className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
                  </button>
                </div>
                <Button
                  size="sm"
                  className="h-7 text-xs"
                  disabled={!apiKeyInput.trim() || saveKey.isPending}
                  onClick={() => saveKey.mutate()}
                >
                  {saveKey.isPending ? "Saving…" : "Save"}
                </Button>
                {provider.hasApiKey && (
                  <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 text-xs"
                    onClick={() => {
                      setIsEditingKey(false);
                      setApiKeyInput("");
                    }}
                  >
                    Cancel
                  </Button>
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {isOllama && (
        <p className="text-xs text-muted-foreground">
          No API key needed. Make sure Ollama is running at{" "}
          <code className="font-mono">http://127.0.0.1:11434</code>
        </p>
      )}
    </div>
  );
}
