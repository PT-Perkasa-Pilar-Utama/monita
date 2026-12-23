import { expect, test } from "bun:test";
import { MAX_IMAGE_BYTES, takeImages, ticketBody } from "@/lib/ticketImages";

const file = (name: string, type = "image/png", size = 1000) => ({ name, type, size });
const MB = 1024 * 1024;

test("a ticket takes images until it has four", () => {
  const three = [file("a"), file("b"), file("c")];
  expect(takeImages([], three)).toEqual({ taken: three, error: "" });
  expect(takeImages([file("x"), file("y")], three)).toEqual({ taken: three.slice(0, 2), error: "A ticket takes up to 4 images." });
  expect(takeImages([...three, file("x")], [file("a")]).taken).toEqual([]);
});

test("a file of another type or over 10 MB stays out and is named, and the others are kept", () => {
  const good = file("shot.png", "image/png", MAX_IMAGE_BYTES);
  expect(takeImages([], [file("clip.gif", "image/gif"), good])).toEqual({ taken: [good], error: "clip.gif is not a PNG, JPEG or WebP image." });
  expect(takeImages([], [good, file("photo.jpg", "image/jpeg", MAX_IMAGE_BYTES + 1)])).toEqual({ taken: [good], error: "photo.jpg is over 10 MB." });
});

test("the images of a ticket stay within 15 MB, and a smaller one still fits after a large one is left out", () => {
  const nine = file("nine.png", "image/png", 9 * MB);
  const seven = file("seven.png", "image/png", 7 * MB);
  const six = file("six.png", "image/png", 6 * MB);
  expect(takeImages([nine], [seven, six])).toEqual({ taken: [six], error: "The images of a ticket must be 15 MB or less together." });
});

test("a ticket with images goes as a form with the images last, and one without goes as JSON", () => {
  const fields = { title: "Export", description: "x" };
  expect(ticketBody(fields, [])).toBe(fields);
  const body = ticketBody(fields, [{ id: 1, file: new File(["1"], "a.png") }, { id: 2, file: new File(["2"], "b.png") }]) as FormData;
  expect([...body.keys()]).toEqual(["title", "description", "images", "images"]);
});
