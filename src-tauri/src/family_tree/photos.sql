-- A confirmed photo or video of a person. Originals are never copied or changed.
-- `folder` is the workspace folder and `path` is relative to it. The link keeps the
-- exact person it was made for, also after a merge.
CREATE TABLE photo_links (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    person_id TEXT NOT NULL,
    folder TEXT NOT NULL CHECK (length(folder) BETWEEN 1 AND 4096),
    path TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 32767),
    version TEXT NOT NULL CHECK (version LIKE 'source-v1:%'),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    UNIQUE (dataset_id, person_id, folder, path),
    FOREIGN KEY (dataset_id, person_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT
) STRICT;
