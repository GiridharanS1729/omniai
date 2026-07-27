import { ChevronDown } from "lucide-react";
import { useQuery } from "@tanstack/react-query";
import { commands } from "@/lib/tauri/commands";
import { useSettingsStore } from "@/stores/settings";
import { truncate } from "@/lib/utils";
import * as DropdownMenu from "@radix-ui/react-dropdown-menu";

interface ModelSelectorProps {
  conversationId: string;
}

export function ModelSelector({ conversationId: _conversationId }: ModelSelectorProps) {
  const { defaultProviderId, defaultModel, setDefaultProvider, setDefaultModel } = useSettingsStore();

  const { data: providers = [] } = useQuery({
    queryKey: ["providers"],
    queryFn: () => commands.listProviders(),
  });

  const activeProvider = providers.find((p) => p.id === defaultProviderId) ?? providers[0];

  const { data: models = [] } = useQuery({
    queryKey: ["provider-models", activeProvider?.id],
    queryFn: () => (activeProvider ? commands.listProviderModels(activeProvider.id) : Promise.resolve([])),
    enabled: !!activeProvider,
  });

  const activeModel = models.find((m) => m.id === defaultModel) ?? models[0];

  if (providers.length === 0) {
    return (
      <div className="border-b border-border px-4 py-2 text-xs text-muted-foreground">
        No providers configured — go to Settings to add one.
      </div>
    );
  }

  return (
    <div className="border-b border-border px-4 py-2 flex items-center gap-2">
      {/* Provider selector */}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger className="flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground transition-colors rounded px-1.5 py-0.5 hover:bg-accent">
          <span>{activeProvider?.displayName ?? "Provider"}</span>
          <ChevronDown className="h-3 w-3" />
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content className="bg-popover border border-border rounded-md shadow-lg py-1 z-50 min-w-[140px]">
            {providers.map((p) => (
              <DropdownMenu.Item
                key={p.id}
                className="text-xs px-3 py-1.5 cursor-pointer text-foreground hover:bg-accent outline-none"
                onSelect={() => {
                  setDefaultProvider(p.id);
                  setDefaultModel(undefined);
                }}
              >
                {p.displayName}
              </DropdownMenu.Item>
            ))}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>

      <span className="text-muted-foreground/40">/</span>

      {/* Model selector */}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger className="flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground transition-colors rounded px-1.5 py-0.5 hover:bg-accent">
          <span>{activeModel ? truncate(activeModel.displayName, 30) : "Select model"}</span>
          <ChevronDown className="h-3 w-3" />
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content className="bg-popover border border-border rounded-md shadow-lg py-1 z-50 min-w-[180px] max-h-[240px] overflow-y-auto">
            {models.length === 0 ? (
              <div className="text-xs text-muted-foreground px-3 py-2">No models available</div>
            ) : (
              models.map((m) => (
                <DropdownMenu.Item
                  key={m.id}
                  className="text-xs px-3 py-1.5 cursor-pointer text-foreground hover:bg-accent outline-none flex items-center gap-2"
                  onSelect={() => setDefaultModel(m.id)}
                >
                  <span className="flex-1">{m.displayName}</span>
                  {m.isPreview && (
                    <span className="text-[9px] text-muted-foreground bg-surface-3 rounded px-1">preview</span>
                  )}
                </DropdownMenu.Item>
              ))
            )}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    </div>
  );
}
