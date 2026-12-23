import type { ReactElement } from "react";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { t } from "@/lib/i18n";

/** The reporter's ref ID. The value is a credential, so the browser neither fills nor checks it. */
export function RefIdField({ id, value, error, onChange, className }: { id: string; value: string; error: string | undefined; onChange: (v: string) => void; className?: string }): ReactElement {
  return (
    <Field data-invalid={error ? true : undefined} className={className}>
      <FieldLabel htmlFor={id} required>
        {t("Your ref ID")}
      </FieldLabel>
      <Input id={id} autoComplete="off" spellCheck={false} className="font-mono" placeholder="rf_…" aria-required aria-invalid={error ? true : undefined} value={value} onChange={(e) => onChange(e.target.value)} />
      {error && <FieldError>{error}</FieldError>}
    </Field>
  );
}
