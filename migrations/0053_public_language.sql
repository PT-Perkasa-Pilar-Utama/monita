-- Q71: the project's public pages offer Indonesian beside English. Off until its owner turns it on.
ALTER TABLE projects ADD COLUMN offer_indonesian INTEGER NOT NULL DEFAULT 0 CHECK (offer_indonesian IN (0, 1));
