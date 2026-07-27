import { useSettingsStore } from "@/stores/settings";
import { Label } from "@/components/ui/label";
import * as Switch from "@radix-ui/react-switch";
import { cn } from "@/lib/utils";

export function GeneralSettings() {
  const {
    sendOnEnter,
    setSendOnEnter,
    showTokenCounts,
    setShowTokenCounts,
    openNewChatOnActivate,
    setOpenNewChatOnActivate,
    fontSize,
    setFontSize,
  } = useSettingsStore();

  return (
    <div className="space-y-6 max-w-xl">
      <div>
        <h2 className="text-base font-semibold">General</h2>
        <p className="text-xs text-muted-foreground mt-0.5">App-wide preferences.</p>
      </div>

      <SettingRow
        label="Send on Enter"
        description="Press Enter to send (Shift+Enter for newline)"
      >
        <ToggleSwitch checked={sendOnEnter} onCheckedChange={setSendOnEnter} />
      </SettingRow>

      <SettingRow
        label="Show token counts"
        description="Display input/output tokens in messages"
      >
        <ToggleSwitch checked={showTokenCounts} onCheckedChange={setShowTokenCounts} />
      </SettingRow>

      <SettingRow
        label="New chat on open"
        description="Start a new chat from the shortcut or menu bar"
      >
        <ToggleSwitch
          checked={openNewChatOnActivate}
          onCheckedChange={setOpenNewChatOnActivate}
        />
      </SettingRow>

      <SettingRow label="Font size" description="Message text size">
        <div className="flex gap-1">
          {(["sm", "md", "lg"] as const).map((s) => (
            <button
              key={s}
              onClick={() => setFontSize(s)}
              className={cn(
                "px-2.5 py-1 rounded text-xs transition-colors",
                fontSize === s
                  ? "bg-primary text-primary-foreground"
                  : "bg-secondary text-secondary-foreground hover:bg-secondary/80"
              )}
            >
              {s.toUpperCase()}
            </button>
          ))}
        </div>
      </SettingRow>
    </div>
  );
}

function SettingRow({
  label,
  description,
  children,
}: {
  label: string;
  description?: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div>
        <Label className="text-sm">{label}</Label>
        {description && <p className="text-xs text-muted-foreground mt-0.5">{description}</p>}
      </div>
      {children}
    </div>
  );
}

function ToggleSwitch({
  checked,
  onCheckedChange,
}: {
  checked: boolean;
  onCheckedChange: (v: boolean) => void;
}) {
  return (
    <Switch.Root
      checked={checked}
      onCheckedChange={onCheckedChange}
      className={cn(
        "relative inline-flex h-5 w-9 cursor-pointer rounded-full border-2 border-transparent transition-colors",
        checked ? "bg-primary" : "bg-secondary"
      )}
    >
      <Switch.Thumb
        className={cn(
          "block h-4 w-4 rounded-full bg-white shadow transition-transform",
          checked ? "translate-x-4" : "translate-x-0"
        )}
      />
    </Switch.Root>
  );
}
