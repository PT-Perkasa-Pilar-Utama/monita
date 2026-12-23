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
  { key: "uptime", title: "Uptime", description: "Shows how each public system has done over the last 90 days, and this tab is always on.", locked: true },
  { key: "incidents", title: "Incidents", description: "Shows current problems and past incidents, with the updates your team posts." },
  { key: "known_issues", title: "Issues", description: "Shows the bugs your team is working on, and visitors see only the title." },
  { key: "report", title: "Ticket", description: "Lets people report a bug and follow its progress with their ref ID." },
  { key: "changelog", title: "Changelog", description: "Shows what changed in each release, one version at a time." },
];
const KEYS: (keyof PublicPages)[] = ["incidents", "known_issues", "report", "changelog"];

type LangKey = "english" | "indonesian";

const LANGUAGES: CheckCard<LangKey>[] = [
  { key: "english", title: "English", description: "Every status page is in English unless the visitor picks another language.", locked: true },
  { key: "indonesian", title: "Indonesian", description: "Adds an EN and ID switch to the page, and a link with lang=id opens it in Indonesian." },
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
      description="Monita translates its own text, and what your team writes, such as incident updates, stays as it is."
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
      description="Choose what people see on your status page, where only the monitors and heartbeats you mark as public appear."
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
