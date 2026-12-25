-- Stories and shared moments. Births, homes and marriages stay facts and partnerships.
CREATE TABLE events (
    dataset_id TEXT NOT NULL REFERENCES datasets(id) ON DELETE RESTRICT,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    kind TEXT NOT NULL CHECK (kind IN ('story', 'celebration', 'travel', 'milestone', 'other')),
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    started TEXT CHECK (length(started) <= 40),
    ended TEXT CHECK (length(ended) <= 40),
    place TEXT NOT NULL CHECK (length(place) <= 300),
    detail TEXT NOT NULL CHECK (length(detail) <= 20000),
    certainty TEXT NOT NULL CHECK (certainty IN ('unknown', 'certain', 'probable', 'uncertain', 'disputed')),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id)
) STRICT;

CREATE TABLE event_people (
    dataset_id TEXT NOT NULL,
    event_id TEXT NOT NULL,
    person_id TEXT NOT NULL,
    PRIMARY KEY (dataset_id, event_id, person_id),
    FOREIGN KEY (dataset_id, event_id) REFERENCES events(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, person_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT
) STRICT;
CREATE INDEX event_people_person ON event_people(dataset_id, person_id);

CREATE TABLE event_citations (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    source_id TEXT NOT NULL,
    event_id TEXT NOT NULL,
    detail TEXT NOT NULL CHECK (length(detail) <= 2000),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    FOREIGN KEY (dataset_id, source_id) REFERENCES sources(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, event_id) REFERENCES events(dataset_id, id) ON DELETE RESTRICT
) STRICT;
CREATE INDEX event_citations_event ON event_citations(dataset_id, event_id);

-- Like `photo_links`, for an event.
CREATE TABLE event_photos (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    event_id TEXT NOT NULL,
    folder TEXT NOT NULL CHECK (length(folder) BETWEEN 1 AND 4096),
    path TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 32767),
    version TEXT NOT NULL CHECK (version LIKE 'source-v1:%'),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    UNIQUE (dataset_id, event_id, folder, path),
    FOREIGN KEY (dataset_id, event_id) REFERENCES events(dataset_id, id) ON DELETE RESTRICT
) STRICT;
