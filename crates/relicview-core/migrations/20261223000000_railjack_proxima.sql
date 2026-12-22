-- Railjack missions are in a planet's Proxima, e.g. "Venus Proxima", but the drop data
-- names most of them by the bare planet ("Venus"). New downloads are fixed on import
-- (see src/railjack.rs); this renames what's already stored.
--
-- A node is a Railjack node if it has a Skirmish mission. Its caches ("Beacon Shield
-- Ring (Caches)") have the game mode "Caches", like regular Sabotage caches ("Ishtar
-- (Caches)"), so they're recognized by node name. The Veil Proxima already has its
-- full name.

-- "Beacon Shield Ring (Caches)" -> "Beacon Shield Ring".
CREATE TEMP VIEW node_names AS
SELECT id,
       planet,
       CASE WHEN instr(node, ' (') > 0 THEN substr(node, 1, instr(node, ' (') - 1)
            ELSE node END AS name
  FROM missions;

CREATE TEMP TABLE railjack_node_names AS
SELECT DISTINCT n.name
  FROM node_names n JOIN missions m ON m.id = n.id
 WHERE m.game_mode = 'Skirmish';

UPDATE missions
   SET planet = planet || ' Proxima'
 WHERE planet NOT LIKE '% Proxima'
   AND id IN (SELECT id FROM node_names WHERE name IN (SELECT name FROM railjack_node_names));

-- Cached search results name places "Venus/Beacon Shield Ring (Caches), Rot A".
CREATE TEMP VIEW place_parts AS
SELECT rowid AS row,
       substr(place, 1, instr(place, '/') - 1) AS planet,
       substr(place, instr(place, '/') + 1) AS node_and_rest
  FROM drops
 WHERE instr(place, '/') > 0;

UPDATE drops
   SET place = (SELECT p.planet || ' Proxima/' || p.node_and_rest
                  FROM place_parts p WHERE p.row = drops.rowid)
 WHERE rowid IN (
       SELECT p.row
         FROM place_parts p
        WHERE p.planet NOT LIKE '% Proxima'
          AND CASE WHEN instr(p.node_and_rest, ' (') > 0
                   THEN substr(p.node_and_rest, 1, instr(p.node_and_rest, ' (') - 1)
                   ELSE p.node_and_rest END
              IN (SELECT name FROM railjack_node_names));

DROP VIEW place_parts;
DROP TABLE railjack_node_names;
DROP VIEW node_names;
