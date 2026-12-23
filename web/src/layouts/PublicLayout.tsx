import { useEffect, useState } from "react";
import type { ReactElement } from "react";
import { Link, Outlet, useLocation, useParams, useSearchParams } from "react-router-dom";
import { ProjectBadge } from "@/components/app/ProjectBadge";
import { Activity, AlertTriangle, Bug, ExternalLink, ListChecks, ScrollText } from "@/components/icons";
import { PageFrame } from "@/components/layout/Page";
import { PageTabs } from "@/components/layout/PageTabs";
import { ThemeToggle } from "@/components/layout/ThemeToggle";
import { langOf, setLang, t, withLang } from "@/lib/i18n";
import type { Lang } from "@/lib/i18n";
import { readLocal, writeLocal } from "@/lib/store";
import { setOffset } from "@/lib/time";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import type { PublicPages, PublicSite } from "@/lib/types";
import { useApi } from "@/lib/useApi";
import { cn } from "@/lib/utils";
import { NotFound } from "@/pages/NotFound";

const KEY = "monita.lang";

/**
 * The page's language: what `?lang=` asks for, else the visitor's last choice here, else English.
 * Indonesian stays in the URL from tab to tab, so a copied link opens in it. A project that does
 * not offer it is always in English.
 */
function useLang(offered: Lang[]): [Lang, (next: Lang) => void] {
  const [params, setParams] = useSearchParams();
  const [kept, setKept] = useState<Lang>(() => (readLocal(KEY) === "id" ? "id" : "en"));
  const asked = langOf(params);
  const wanted = asked ?? kept;
  const lang: Lang = offered.includes(wanted) ? wanted : "en";
  const missing = lang === "id" && asked === null;
  useEffect(() => {
    if (asked) setKept(asked);
  }, [asked]);
  useEffect(() => {
    if (missing) setParams((p) => withLang(p, "id"), { replace: true, preventScrollReset: true });
  }, [missing, setParams]);
  useEffect(() => {
    document.documentElement.lang = lang;
    return () => {
      document.documentElement.lang = "en";
    };
  }, [lang]);
  const choose = (next: Lang): void => {
    writeLocal(KEY, next);
    setParams((p) => withLang(p, next), { replace: true, preventScrollReset: true });
  };
  return [lang, choose];
}

/** EN and ID side by side, with the page's language marked. */
function LangToggle({ lang, onChoose }: { lang: Lang; onChoose: (next: Lang) => void }): ReactElement {
  return (
    <ToggleGroup type="single" variant="outline" size="sm" aria-label={t("Language")} value={lang} onValueChange={(v) => v && onChoose(v as Lang)}>
      <ToggleGroupItem value="en" aria-label="English" className="px-2 text-xs">
        EN
      </ToggleGroupItem>
      <ToggleGroupItem value="id" aria-label="Bahasa Indonesia" className="px-2 text-xs">
        ID
      </ToggleGroupItem>
    </ToggleGroup>
  );
}

/** A project's public pages: no sign-in, the project's name, its public tabs and a footer. */
export function PublicLayout(): ReactElement | null {
  const { slug = "" } = useParams();
  const { pathname } = useLocation();
  const p = useApi<PublicSite>(`/public/${encodeURIComponent(slug)}`);
  const [lang, chooseLang] = useLang(p.data?.languages ?? ["en"]);
  if (p.error?.status === 404) return <NotFound />;
  if (!p.data) return null;
  setOffset(p.data.utc_offset_min);
  setLang(lang);
  const site: PublicSite & { lang: Lang } = { ...p.data, lang };
  const base = `/status/${p.data.slug}`;
  const shown = p.data.pages;
  const tabs: { key: keyof PublicPages; to: string; label: string; icon: typeof Activity; match?: string[] }[] = [
    { key: "incidents", to: `${base}/incidents`, label: t("Incidents"), icon: AlertTriangle, match: [`${base}/history`] },
    { key: "known_issues", to: `${base}/issues`, label: t("Issues"), icon: ListChecks },
    { key: "report", to: `${base}/ticket`, label: t("Ticket"), icon: Bug },
    { key: "changelog", to: `${base}/changelog`, label: t("Changelog"), icon: ScrollText },
  ];
  // A tab the project turned off is not found by URL either; its JSON answers 404 too.
  const hidden = tabs.some((t) => !shown[t.key] && [t.to, ...(t.match ?? [])].some((to) => pathname.startsWith(to)));
  return (
    <div className="flex min-h-dvh flex-col">
      <header className="sticky top-0 z-40 border-b bg-background" data-has-tabs="">
        <div className="px-4 sm:px-8 lg:px-12">
          <div className="mx-auto flex h-14 max-w-app items-center gap-3">
            <Link to={base} className="flex min-w-0 items-center gap-2 text-lg font-semibold tracking-tight">
              <ProjectBadge name={p.data.name} iconUrl={p.data.icon_url} className="size-[26px] rounded-md text-xs" />
              <span className="truncate">{p.data.name}</span>
            </Link>
            {p.data.homepage_url && (
              <a
                href={p.data.homepage_url}
                rel="noreferrer"
                className="ml-auto flex min-w-0 items-center gap-1.5 text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
              >
                {/* Beside the language switch a phone has room for the icon only. */}
                <span className={cn("truncate", p.data.languages.length > 1 && "max-sm:sr-only")}>{p.data.homepage_url.replace(/^https?:\/\//, "").replace(/\/$/, "")}</span>
                <ExternalLink className="size-3.5 shrink-0" />
              </a>
            )}
            <span className={cn("flex shrink-0 items-center gap-2", !p.data.homepage_url && "ml-auto")}>
              {p.data.languages.length > 1 && <LangToggle lang={lang} onChoose={chooseLang} />}
              <ThemeToggle />
            </span>
          </div>
        </div>
        <PageTabs
          label={t("Public pages")}
          center
          tabs={[{ to: base, label: t("Uptime"), icon: Activity, end: true, match: [`${base}/uptime`] }, ...tabs.filter((t) => shown[t.key]).map(({ to, label, icon, match }) => ({ to, label, icon, ...(match ? { match } : {}) }))]}
        />
      </header>
      <PageFrame>
        {/* `site` is a new object on every render, so each page redraws its text when the language changes. */}
        {hidden ? <NotFound /> : <Outlet context={site} />}
      </PageFrame>
      <footer className="mt-auto px-4 py-8 text-center text-sm text-muted-foreground">
        {t("Powered by")}{" "}
        <a href="https://github.com/PT-Perkasa-Pilar-Utama/monita" className="underline-offset-4 hover:text-foreground hover:underline">
          Monita
        </a>
      </footer>
    </div>
  );
}
