import type { ReactElement } from "react";
import { Moon, Sun } from "@/components/icons";
import { useTheme } from "@/components/layout/ThemeProvider";
import { Button } from "@/components/ui/button";
import { t } from "@/lib/i18n";

/** One button that switches between the light and the dark theme. */
export function ThemeToggle({ className }: { className?: string }): ReactElement {
  const { resolved, setTheme } = useTheme();
  const next = resolved === "dark" ? "light" : "dark";
  const label = next === "light" ? t("Switch to the light theme") : t("Switch to the dark theme");
  return (
    <Button
      variant="ghost"
      size="icon"
      className={className}
      onClick={() => setTheme(next)}
      aria-label={label}
      title={label}
    >
      {resolved === "dark" ? <Sun /> : <Moon />}
    </Button>
  );
}
