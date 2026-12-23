-- Images on tickets (decisions Q64 to Q70). The file is in the data folder or the bucket, under
-- `key`; this row is what Monita knows of it. The team reads it, and no public page does (SEC-14).
CREATE TABLE ticket_images (
    -- Never used again, so a slow form cannot take the image that got a swept one's number.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- Null before the ticket is written, and again once it is deleted with its project. A row that
    -- is an hour old and has no ticket is cleared by the daily job, file first.
    ticket_id INTEGER REFERENCES tickets(id) ON DELETE SET NULL,
    -- The reporter's ref ID, whose images count toward the daily caps with or without a ticket.
    -- Null for the team's.
    ref_id INTEGER REFERENCES ref_ids(id) ON DELETE SET NULL,
    key TEXT NOT NULL UNIQUE,
    -- `local`, or the address of the bucket the file is in.
    place TEXT NOT NULL,
    mime TEXT NOT NULL CHECK (mime IN ('image/png', 'image/jpeg', 'image/webp')),
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX ticket_images_ticket ON ticket_images (ticket_id, created_at);
CREATE INDEX ticket_images_ref ON ticket_images (ref_id, created_at);
