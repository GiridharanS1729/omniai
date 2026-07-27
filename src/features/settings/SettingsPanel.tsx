import { useState } from "react";
import { ProvidersSettings } from "./ProvidersSettings";
import { GeneralSettings } from "./GeneralSettings";
import { cn } from "@/lib/utils";

type Tab = "providers" | "general";

export function SettingsPanel() {
  const [tab, setTab] = useState<Tab>("providers");

  return (
    <div className="flex h-full">
      {/* Settings nav */}
      <nav className="w-[180px] flex-shrink-0 border-r border-border p-3 space-y-0.5">
        <p className="text-xs text-muted-foreground font-medium px-2 py-1 mb-2">Settings</p>
        {(["providers", "general"] as Tab[]).map((t) => (
          <button
            key={t}
            onClick={() => setTab(t)}
            className={cn(
              "w-full text-left px-2 py-1.5 rounded text-xs capitalize transition-colors",
              tab === t
                ? "bg-accent text-accent-foreground font-medium"
                : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
            )}
          >
            {t}
          </button>
        ))}
      </nav>

      {/* Settings content */}
      <div className="flex-1 overflow-y-auto p-6">
        {tab === "providers" ? <ProvidersSettings /> : <GeneralSettings />}
      </div>
    </div>
  );
}
