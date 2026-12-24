-- Expandable sections the user opened or closed (e.g. a part's relic list, a Game state
-- section), by section key; open = 1 or 0. Only sections that differ from how they
-- start have a row. Settings -> Layout -> "Reset sections" empties it.
--
-- (Preferences moved from one JSON row to one row per option in the same version. The
-- `preferences` table already has that shape, so only its contents change: the app
-- splits the old row the first time it reads it.)
CREATE TABLE section_states (
    key  TEXT PRIMARY KEY,
    open INTEGER NOT NULL
) WITHOUT ROWID;
