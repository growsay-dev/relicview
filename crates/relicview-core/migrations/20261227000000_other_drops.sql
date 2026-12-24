-- Rewards a non-Prime warframe's or weapon's parts can come from, besides star chart
-- missions and bounties: enemies' blueprint drops, key missions, special missions
-- (Arbitrations, the Kuva Flood, ...) and the Sortie. Replaced with the rest of the drop
-- tables.
CREATE TABLE other_drops (
    kind     TEXT NOT NULL, -- 'enemy', 'key', 'special' or 'sortie'
    source   TEXT NOT NULL, -- the enemy, key or mission, e.g. 'Exploiter Orb'
    rotation TEXT,          -- 'A'/'B'/'C' for rewards that rotate
    item     TEXT NOT NULL,
    rarity   TEXT NOT NULL,
    chance   REAL NOT NULL  -- percent per reward, or per kill for an enemy
);
CREATE INDEX idx_other_drops_item ON other_drops (item);
