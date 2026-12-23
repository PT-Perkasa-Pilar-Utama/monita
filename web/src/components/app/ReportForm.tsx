import { useState } from "react";
import type { FormEvent, ReactElement } from "react";
import { ImagesField } from "@/components/app/ImagesField";
import { RefIdField } from "@/components/app/RefIdField";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter } from "@/components/ui/card";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Spinner } from "@/components/ui/spinner";
import { Textarea } from "@/components/ui/textarea";
import { api, ApiError, asApiError, dropField } from "@/lib/api";
import { said, t } from "@/lib/i18n";
import { ticketBody } from "@/lib/ticketImages";
import type { PickedImage } from "@/lib/ticketImages";

const EMPTY = { title: "", description: "", page_url: "" };

/** The public bug report. What happened sits at the left and what shows it at the right, so the
 * whole form fits a laptop's screen; a phone gets one column in the same order. */
export function ReportForm({ slug, refId, onRefId, onSent }: { slug: string; refId: string; onRefId: (v: string) => void; onSent: (number: number) => void }): ReactElement {
  const [form, setForm] = useState(EMPTY);
  const [images, setImages] = useState<PickedImage[]>([]);
  const [error, setError] = useState<ApiError | null>(null);
  const [sending, setSending] = useState(false);
  const forget = (field: string): void => setError((e) => e && dropField(e, field));
  const set = (k: keyof typeof EMPTY, v: string): void => {
    setForm((f) => ({ ...f, [k]: v }));
    forget(k);
  };
  const err = (k: string): string | undefined => {
    const message = error?.fields[k];
    return message && said(message);
  };
  const send = async (e: FormEvent): Promise<void> => {
    e.preventDefault();
    setSending(true);
    setError(null);
    try {
      const made = await api<{ number: number }>(`/public/${slug}/report`, "POST", ticketBody({ ref_id: refId, ...form }, images));
      onSent(made.number);
    } catch (e) {
      setError(asApiError(e));
    } finally {
      setSending(false);
    }
  };
  const formError = error && Object.keys(error.fields).length === 0 ? said(error.message) : undefined;
  return (
    <Card className="gap-0 py-0">
      <form onSubmit={(e) => void send(e)} noValidate>
        <CardContent className="grid gap-x-8 gap-y-5 py-5 lg:grid-cols-2">
          <div className="flex min-w-0 flex-col gap-5">
            <RefIdField
              id="r-ref"
              value={refId}
              error={err("ref_id")}
              onChange={(v) => {
                onRefId(v);
                forget("ref_id");
              }}
            />
            <Field data-invalid={err("title") ? true : undefined}>
              <FieldLabel htmlFor="r-title" required>
                {t("What went wrong")}
              </FieldLabel>
              <Input id="r-title" maxLength={120} aria-required aria-invalid={err("title") ? true : undefined} value={form.title} onChange={(e) => set("title", e.target.value)} placeholder={t("The Export button stays grey")} />
              {err("title") && <FieldError>{err("title")}</FieldError>}
            </Field>
            <Field data-invalid={err("description") ? true : undefined}>
              <FieldLabel htmlFor="r-description" required>
                {t("What happened")}
              </FieldLabel>
              <Textarea id="r-description" className="min-h-24" aria-required aria-invalid={err("description") ? true : undefined} placeholder={t("What you did, what you expected, what happened.")} value={form.description} onChange={(e) => set("description", e.target.value)} />
              {err("description") && <FieldError>{err("description")}</FieldError>}
            </Field>
          </div>
          <div className="flex min-w-0 flex-col gap-5">
            <ImagesField
              className="lg:flex-1"
              images={images}
              error={error?.fields["images"]}
              onChange={(v) => {
                setImages(v);
                forget("images");
              }}
            />
            <Field data-invalid={err("page_url") ? true : undefined}>
              <FieldLabel htmlFor="r-url">{t("Page where it happened")}</FieldLabel>
              <Input id="r-url" type="url" className="font-mono" aria-invalid={err("page_url") ? true : undefined} value={form.page_url} onChange={(e) => set("page_url", e.target.value)} placeholder="https://" />
              {err("page_url") && <FieldError>{err("page_url")}</FieldError>}
            </Field>
          </div>
        </CardContent>
        <CardFooter className="flex-wrap justify-between gap-3 border-t py-3 [.border-t]:pt-3">
          {formError ? (
            <p role="alert" className="text-sm text-destructive">
              {formError}
            </p>
          ) : (
            <span className="text-sm text-muted-foreground">{t("Do not include sensitive information.")}</span>
          )}
          <Button type="submit" disabled={sending}>
            {sending && <Spinner data-icon="inline-start" />}
            {t("Send report")}
          </Button>
        </CardFooter>
      </form>
    </Card>
  );
}
