-- Normalized copy of the full drop-table dump (drops.warframestat.us/data/all.json).
-- Replaced wholesale whenever the dump's hash changes.

CREATE TABLE missions (
    id        INTEGER PRIMARY KEY,
    planet    TEXT    NOT NULL,
    node      TEXT    NOT NULL,
    game_mode TEXT    NOT NULL,
    is_event  INTEGER NOT NULL,
    UNIQUE (planet, node)
);

CREATE TABLE mission_rewards (
    mission_id INTEGER NOT NULL REFERENCES missions (id) ON DELETE CASCADE,
    rotation   TEXT,             -- 'A'/'B'/'C', NULL = single end-of-mission reward
    item       TEXT    NOT NULL,
    rarity     TEXT    NOT NULL,
    chance     REAL    NOT NULL  -- percent per reward
);
CREATE INDEX idx_mission_rewards_item ON mission_rewards (item);

CREATE TABLE relics (
    id        INTEGER PRIMARY KEY,
    full_name TEXT NOT NULL UNIQUE, -- 'Axi A6 Relic', as mission rewards name it
    tier      TEXT NOT NULL,
    name      TEXT NOT NULL
);

CREATE TABLE relic_rewards (
    relic_id   INTEGER NOT NULL REFERENCES relics (id) ON DELETE CASCADE,
    refinement TEXT    NOT NULL, -- Intact / Exceptional / Flawless / Radiant
    item       TEXT    NOT NULL,
    rarity     TEXT    NOT NULL,
    chance     REAL    NOT NULL,
    PRIMARY KEY (relic_id, refinement, item)
);
CREATE INDEX idx_relic_rewards_item ON relic_rewards (item);

-- Small key/value tables: data version info, and user preferences (JSON values).
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE preferences (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
