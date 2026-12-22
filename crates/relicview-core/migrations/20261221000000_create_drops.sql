-- Cached drop-table rows from api.warframestat.us.
-- sqlx runs every file in this folder once, in filename order (like Flyway).
CREATE TABLE IF NOT EXISTS drops (
    id         INTEGER PRIMARY KEY,
    place      TEXT    NOT NULL,
    item       TEXT    NOT NULL,
    rarity     TEXT,
    chance     REAL    NOT NULL,
    fetched_at INTEGER NOT NULL DEFAULT (unixepoch()),
    UNIQUE (place, item, rarity)
);

CREATE INDEX IF NOT EXISTS idx_drops_place ON drops (place);
CREATE INDEX IF NOT EXISTS idx_drops_item  ON drops (item);
