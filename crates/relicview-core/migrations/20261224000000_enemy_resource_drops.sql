-- Resources that enemies drop themselves (the drop tables' "resourceByAvatar" list),
-- e.g. Neural Sensors from Raptors. Replaced with the rest of the drop tables.
CREATE TABLE enemy_resource_drops (
    enemy    TEXT NOT NULL,
    resource TEXT NOT NULL,
    chance   REAL NOT NULL  -- percent per kill
);
CREATE INDEX idx_enemy_resource_drops_resource ON enemy_resource_drops (resource);
