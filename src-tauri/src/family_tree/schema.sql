CREATE TABLE family_owner (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    workspace_id TEXT NOT NULL CHECK (length(workspace_id) > 0)
) STRICT;

CREATE TABLE datasets (
    id TEXT PRIMARY KEY NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 200)
) STRICT;

CREATE TABLE persons (
    dataset_id TEXT NOT NULL REFERENCES datasets(id) ON DELETE RESTRICT,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    display_name TEXT NOT NULL CHECK (length(trim(display_name)) BETWEEN 1 AND 200),
    PRIMARY KEY (dataset_id, id)
) STRICT;
