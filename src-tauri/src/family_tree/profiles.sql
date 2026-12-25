ALTER TABLE persons ADD COLUMN biography TEXT NOT NULL DEFAULT '' CHECK (length(biography) <= 20000);
ALTER TABLE persons ADD COLUMN revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0);

-- A merge is one row that can be taken back. No record of either person moves.
CREATE TABLE person_merges (
    dataset_id TEXT NOT NULL,
    merged_id TEXT NOT NULL,
    kept_id TEXT NOT NULL,
    PRIMARY KEY (dataset_id, merged_id),
    FOREIGN KEY (dataset_id, merged_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, kept_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    CHECK (merged_id <> kept_id)
) STRICT;

CREATE TABLE person_names (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    person_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('birth', 'married', 'nickname', 'religious', 'other')),
    value TEXT NOT NULL CHECK (length(trim(value)) BETWEEN 1 AND 200),
    certainty TEXT NOT NULL CHECK (certainty IN ('unknown', 'certain', 'probable', 'uncertain', 'disputed')),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    FOREIGN KEY (dataset_id, person_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT
) STRICT;
CREATE INDEX person_names_person ON person_names(dataset_id, person_id);

CREATE TABLE person_facts (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    person_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('birth', 'death', 'burial', 'residence', 'migration', 'occupation', 'education', 'other')),
    date TEXT CHECK (length(date) <= 40),
    place TEXT NOT NULL CHECK (length(place) <= 300),
    detail TEXT NOT NULL CHECK (length(detail) <= 2000),
    certainty TEXT NOT NULL CHECK (certainty IN ('unknown', 'certain', 'probable', 'uncertain', 'disputed')),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    FOREIGN KEY (dataset_id, person_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT
) STRICT;
CREATE INDEX person_facts_person ON person_facts(dataset_id, person_id);

CREATE TABLE parent_links (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    parent_id TEXT NOT NULL,
    child_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('biological', 'adoptive', 'guardian', 'step')),
    started TEXT CHECK (length(started) <= 40),
    ended TEXT CHECK (length(ended) <= 40),
    detail TEXT NOT NULL CHECK (length(detail) <= 2000),
    certainty TEXT NOT NULL CHECK (certainty IN ('unknown', 'certain', 'probable', 'uncertain', 'disputed')),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    FOREIGN KEY (dataset_id, parent_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, child_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    CHECK (parent_id <> child_id)
) STRICT;
CREATE INDEX parent_links_parent ON parent_links(dataset_id, parent_id);
CREATE INDEX parent_links_child ON parent_links(dataset_id, child_id);

-- One row per period, so a couple who married twice has two rows.
CREATE TABLE partnerships (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    first_id TEXT NOT NULL,
    second_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('marriage', 'partnership')),
    started TEXT CHECK (length(started) <= 40),
    ended TEXT CHECK (length(ended) <= 40),
    ending TEXT NOT NULL CHECK (ending IN ('none', 'unknown', 'divorce', 'annulment', 'separation', 'death')),
    detail TEXT NOT NULL CHECK (length(detail) <= 2000),
    certainty TEXT NOT NULL CHECK (certainty IN ('unknown', 'certain', 'probable', 'uncertain', 'disputed')),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    FOREIGN KEY (dataset_id, first_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, second_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    CHECK (first_id < second_id),
    CHECK (ending <> 'none' OR ended IS NULL)
) STRICT;
CREATE INDEX partnerships_first ON partnerships(dataset_id, first_id);
CREATE INDEX partnerships_second ON partnerships(dataset_id, second_id);

CREATE TABLE sources (
    dataset_id TEXT NOT NULL REFERENCES datasets(id) ON DELETE RESTRICT,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 300),
    detail TEXT NOT NULL CHECK (length(detail) <= 2000),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id)
) STRICT;

-- Evidence for exactly one statement.
CREATE TABLE citations (
    dataset_id TEXT NOT NULL,
    id TEXT NOT NULL DEFAULT (lower(hex(randomblob(16)))),
    source_id TEXT NOT NULL,
    name_id TEXT,
    fact_id TEXT,
    parent_link_id TEXT,
    partnership_id TEXT,
    detail TEXT NOT NULL CHECK (length(detail) <= 2000),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    PRIMARY KEY (dataset_id, id),
    FOREIGN KEY (dataset_id, source_id) REFERENCES sources(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, name_id) REFERENCES person_names(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, fact_id) REFERENCES person_facts(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, parent_link_id) REFERENCES parent_links(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, partnership_id) REFERENCES partnerships(dataset_id, id) ON DELETE RESTRICT,
    CHECK ((name_id IS NOT NULL) + (fact_id IS NOT NULL) + (parent_link_id IS NOT NULL) + (partnership_id IS NOT NULL) = 1)
) STRICT;
CREATE INDEX citations_name ON citations(dataset_id, name_id);
CREATE INDEX citations_fact ON citations(dataset_id, fact_id);
CREATE INDEX citations_parent_link ON citations(dataset_id, parent_link_id);
CREATE INDEX citations_partnership ON citations(dataset_id, partnership_id);
