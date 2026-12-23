import { useEffect, useId, useState } from "react";
import type { ReactElement } from "react";
import { Upload, X } from "@/components/icons";
import { Button } from "@/components/ui/button";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { IMAGE_TYPES, MAX_IMAGES, previewOf, takeImages } from "@/lib/ticketImages";
import type { PickedImage } from "@/lib/ticketImages";

let lastId = 0;

/** A small copy of a picked file, or its name when the browser cannot read it as a picture. */
function Preview({ file }: { file: File }): ReactElement {
  const [src, setSrc] = useState<string | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  useEffect(() => {
    let shown = true;
    previewOf(file).then(
      (url) => shown && setSrc(url),
      () => shown && setUnreadable(true),
    );
    return () => {
      shown = false;
    };
  }, [file]);
  const box = "size-24 rounded-lg border bg-muted";
  if (src) return <img src={src} alt={file.name} title={file.name} className={`${box} object-contain`} />;
  return <div className={`${box} overflow-hidden p-2 pt-9 text-xs wrap-anywhere text-muted-foreground`}>{unreadable && file.name}</div>;
}

/** The images of a ticket form, each with a small preview and a button that takes it out. */
export function ImagesField({ images, error, onChange }: { images: PickedImage[]; error: string | undefined; onChange: (images: PickedImage[]) => void }): ReactElement {
  const id = useId();
  const [refused, setRefused] = useState("");
  const add = (files: File[]): void => {
    const { taken, error: why } = takeImages(images.length, files);
    setRefused(why);
    if (taken.length > 0) onChange([...images, ...taken.map((file) => ({ id: ++lastId, file }))]);
  };
  const message = refused || error;
  return (
    <Field data-invalid={message ? true : undefined}>
      <FieldLabel htmlFor={id}>Images</FieldLabel>
      {images.length > 0 && (
        <ul className="flex flex-wrap gap-3">
          {images.map((image) => (
            <li key={image.id} className="relative">
              <Preview file={image.file} />
              <Button
                type="button"
                variant="secondary"
                size="icon-sm"
                className="absolute top-1 right-1 size-7"
                aria-label={`Remove ${image.file.name}`}
                onClick={() => {
                  setRefused("");
                  onChange(images.filter((i) => i.id !== image.id));
                }}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div>
        {/* The label is the button, so the file input itself stays hidden and lends it its focus ring. */}
        <input
          id={id}
          type="file"
          multiple
          accept={IMAGE_TYPES.join(",")}
          disabled={images.length >= MAX_IMAGES}
          className="peer sr-only"
          aria-describedby={`${id}-limit`}
          aria-invalid={message ? true : undefined}
          onChange={(e) => {
            const files = [...(e.target.files ?? [])];
            // Cleared, so the same file can be picked again after it is taken out.
            e.target.value = "";
            add(files);
          }}
        />
        <Button asChild variant="outline" size="sm" className="peer-focus-visible:ring-[3px] peer-focus-visible:ring-ring peer-disabled:pointer-events-none peer-disabled:opacity-50">
          <label htmlFor={id} className="cursor-pointer">
            <Upload data-icon="inline-start" />
            Add images
          </label>
        </Button>
      </div>
      <FieldDescription id={`${id}-limit`}>Add up to 4 PNG, JPEG or WebP images of 10 MB or less each.</FieldDescription>
      {message && <FieldError>{message}</FieldError>}
    </Field>
  );
}
