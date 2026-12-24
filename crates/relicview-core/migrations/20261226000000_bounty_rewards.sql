-- Bounty reward tables of the syndicates whose bounties the game picks itself (the drop
-- tables' "zarimanRewards", "entratiLabRewards" and "hexRewards"). Replaced with the
-- rest of the drop tables.
CREATE TABLE bounty_rewards (
    source   TEXT NOT NULL, -- the drop tables' section, e.g. 'zarimanRewards'
    level    TEXT NOT NULL, -- e.g. 'Level  50 - 55 Zariman Bounty'
    rotation TEXT,          -- 'A'/'B'/'C'
    stage    TEXT,          -- e.g. 'Final stage'
    item     TEXT NOT NULL,
    rarity   TEXT NOT NULL,
    chance   REAL NOT NULL  -- percent
);
