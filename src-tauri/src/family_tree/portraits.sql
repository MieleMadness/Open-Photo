-- The linked photo that stands for a person. Without a photo, the person chose none,
-- which also hides the portrait of someone merged into them.
CREATE TABLE portraits (
    dataset_id TEXT NOT NULL,
    person_id TEXT NOT NULL,
    photo_id TEXT,
    PRIMARY KEY (dataset_id, person_id),
    FOREIGN KEY (dataset_id, person_id) REFERENCES persons(dataset_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (dataset_id, photo_id) REFERENCES photo_links(dataset_id, id) ON DELETE RESTRICT
) STRICT;
