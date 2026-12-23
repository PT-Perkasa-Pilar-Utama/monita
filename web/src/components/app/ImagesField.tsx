import { useId, useState } from "react";
import type { ReactElement } from "react";
import { Upload, X } from "@/components/icons";
import { Button } from "@/components/ui/button";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { IMAGE_TYPES, MAX_IMAGES, previewOf, takeImages } from "@/lib/ticketImages";
import type { PickedImage } from "@/lib/ticketImages";

/** The images of a ticket form, each with a small preview and a button that takes it out. */
export function ImagesField({ images, error, onChange }: { images: PickedImage[]; error: string | undefined; onChange: (images: PickedImage[]) => void }): ReactElement {
  const id = useId();
  const [refused, setRefused] = useState("");
  const [reading, setReading] = useState(false);
  const add = async (files: File[]): Promise<void> => {
    const { taken, error: why } = takeImages(images.length, files);
    setRefused(why);
    setReading(true);
    const read: PickedImage[] = [];
    for (const file of taken) {
      try {
        read.push({ file, preview: await previewOf(file) });
      } catch {
        setRefused(`Monita could not read ${file.name}, so pick another image.`);
      }
    }
    setReading(false);
    if (read.length > 0) onChange([...images, ...read]);
  };
  const message = refused || error;
  const full = images.length >= MAX_IMAGES;
  return (
    <Field data-invalid={message ? true : undefined}>
      <FieldLabel htmlFor={id}>Images</FieldLabel>
      {images.length > 0 && (
        <ul className="flex flex-wrap gap-3">
          {images.map((image, n) => (
            <li key={image.preview + n} className="relative">
              <img src={image.preview} alt={image.file.name} title={image.file.name} className="size-24 rounded-lg border bg-muted object-contain" />
              <Button
                type="button"
                variant="secondary"
                size="icon-sm"
                className="absolute top-1 right-1 size-7"
                aria-label={`Remove ${image.file.name}`}
                onClick={() => {
                  setRefused("");
                  onChange(images.filter((i) => i !== image));
                }}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div>
        {/* The label is the button, so the file input itself stays hidden and keeps its focus ring. */}
        <input
          id={id}
          type="file"
          multiple
          accept={IMAGE_TYPES.join(",")}
          disabled={full || reading}
          className="peer sr-only"
          aria-describedby={`${id}-limit`}
          aria-invalid={message ? true : undefined}
          onChange={(e) => {
            const files = [...(e.target.files ?? [])];
            // Cleared, so the same file can be picked again after it is taken out.
            e.target.value = "";
            void add(files);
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
