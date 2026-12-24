import { useState } from "react";
import type { ReactElement } from "react";
import { CheckCards } from "@/components/app/ChoiceCards";
import type { CheckCard } from "@/components/app/ChoiceCards";
import { SettingsSection } from "@/components/app/SettingsSection";
import { ExternalLink } from "@/components/icons";
import { Button } from "@/components/ui/button";
import { Spinner } from "@/components/ui/spinner";
import { api, errorText } from "@/lib/api";
import { useProject } from "@/lib/project";
import { useMe } from "@/lib/session";
import type { PublicPages } from "@/lib/types";
import { toast } from "sonner";
import { BASE } from "@/lib/base";

type TabKey = keyof PublicPages | "uptime";

const TABS: CheckCard<TabKey>[] = [
  { key: "uptime", title: "Uptime", description: "The last 90 days, always on", locked: true },
  { key: "incidents", title: "Incidents", description: "Problems and your updates" },
  { key: "known_issues", title: "Issues", description: "Titles of the bugs you work on" },
  { key: "report", title: "Ticket", description: "A form to report a bug" },
  { key: "changelog", title: "Changelog", description: "What changed in each release" },
];
const KEYS: (keyof PublicPages)[] = ["incidents", "known_issues", "report", "changelog"];

type LangKey = "english" | "indonesian";

const LANGUAGES: CheckCard<LangKey>[] = [
  { key: "english", title: "English", description: "Always on", locked: true },
  { key: "indonesian", title: "Indonesian", description: "Adds a language switch" },
];

/** The languages a visitor can pick. What the team writes is shown as it is written. */
export function StatusLanguageSection(): ReactElement {
  const { project: p, reload } = useProject();
  const [indonesian, setIndonesian] = useState(p.indonesian);
  const [busy, setBusy] = useState(false);
  const save = async (): Promise<void> => {
    setBusy(true);
    try {
      await api(`/projects/${p.slug}/public-languages`, "PUT", { indonesian });
      reload();
      toast.success("Languages saved.");
    } catch (err) {
      toast.error(errorText(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <SettingsSection
      id="languages"
      title="Languages"
      description="What your team writes is shown as written."
      footer={
        <Button onClick={() => void save()} disabled={busy || indonesian === p.indonesian}>
          {busy && <Spinner data-icon="inline-start" />}
          Save changes
        </Button>
      }
    >
      <CheckCards id="lang" legend="Languages" cards={LANGUAGES} value={{ english: true, indonesian }} onChange={(k, on) => k === "indonesian" && setIndonesian(on)} />
    </SettingsSection>
  );
}

/** The status page's address and which tabs visitors see. Uptime always shows. */
export function StatusPageSection(): ReactElement {
  const { project: p, reload } = useProject();
  const { base_url: origin } = useMe();
  const [pages, setPages] = useState<PublicPages>(p.pages);
  const [busy, setBusy] = useState(false);
  const changed = KEYS.some((k) => pages[k] !== p.pages[k]);
  const save = async (): Promise<void> => {
    setBusy(true);
    try {
      await api(`/projects/${p.slug}/public-pages`, "PUT", pages);
      reload();
      toast.success("Status page saved.");
    } catch (err) {
      toast.error(errorText(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <SettingsSection
      id="tabs"
      title="Public tabs"
      description="Only monitors and heartbeats marked as public appear."
      footerNote={
        <a href={`${BASE}/status/${p.slug}`} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 font-mono break-all text-link underline-offset-4 hover:underline">
          {origin}/status/{p.slug}
          <ExternalLink className="size-3.5 shrink-0" />
        </a>
      }
      footer={
        <Button onClick={() => void save()} disabled={busy || !changed}>
          {busy && <Spinner data-icon="inline-start" />}
          Save changes
        </Button>
      }
    >
      <CheckCards
        id="tab"
        legend="Public tabs"
        cards={TABS}
        value={{ ...pages, uptime: true }}
        onChange={(k, on) => k !== "uptime" && setPages({ ...pages, [k]: on })}
      />
    </SettingsSection>
  );
}
