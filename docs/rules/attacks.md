# Attacks, movement and summons — rules specification

Clean-room description of how the official fight generator resolves weapon and chip uses,
equipping, walking, forced movement, areas, line of sight, pathfinding and summons. It was
written by reading the Java generator for facts only; everything below is in our own words.

Source root for every citation: `leek-wars-generator/src/main/java/com/leekwars/generator/`.
Citations are `File.java:line` (path omitted when the file name is unique). **Open:** marks
behaviour that is ambiguous, looks unintended, or may differ between generator versions.

Out of scope here (other specs): the per-effect formulas (damage, heal, shields, …), turn
order at fight start, start-of-turn poison processing, LeekScript operation costs.

---

## 0. Vocabulary

- **Entity**: leek, bulb/plant (summon), turret, chest, mob. Each has a *fight id* (`fid`,
  0, 1, 2… in creation order) and a *real id* (`getId`). Log actions always use the fid.
- **Item id** vs **template id**: a weapon or chip has both. Cooldowns, item uses, effect
  ownership (`hasEffect`) and `ADD_*_EFFECT` log actions use the **item id**; the
  `USE_CHIP` and `SET_WEAPON` log actions use the **template id** (`Generator.java:298-302`,
  `Generator.java:322-327`, `ActionUseChip.java:14-17`, `ActionSetWeapon.java:12-14`).
- **TP / MP**: current TP = total TP stat − TP used this turn; same for MP
  (`Entity.java:784-790`). They can be negative if a debuff lowers the total below what
  was already used.
- **Available cell**: walkable (not an obstacle) **and** no entity on it (`Cell.java:129`).
- **Caster cell**: `caster.getCell()` at the moment of the check; a dead entity has no cell.

---

## 1. Map geometry (needed by everything below)

1. The map is `width × height` (18×18 in normal fights). Number of cells:
   `(2·width − 1)·height − (width − 1)` (613 for 18×18) (`Map.java:306`).
2. Cell id → coordinates (all integer arithmetic, Java truncating division):
   - `rowLen = 2·width − 1`, `col = id mod rowLen`, `row = id div rowLen`;
   - `y = row − (col mod width)`;
   - `x = (id − (width − 1)·y) div width` (`Cell.java:42-61`).
   For 18×18: cell 0 = (0,0), cell 1 = (1,−1), cell 17 = (17,−17), cell 18 = (1,0),
   cell 35 = (1,1), cell 612 = (34,0); x ∈ [0,34], y ∈ [−17,17].
3. `getCell(x, y)` returns the cell with those coordinates or "none" when outside the
   diamond (coordinate box lookup, holes are "none") (`Map.java:407-414`).
4. The four neighbours are exactly the coordinate neighbours: NORTH = (0,−1),
   EAST = (+1,0), SOUTH = (0,+1), WEST = (−1,0) (`Map.java:840-854`; verified equivalent to
   the id-offset formulation for every cell of an 18×18 map).
5. **Neighbour iteration order** used by every search (A\*, BFS): **SOUTH, WEST, NORTH,
   EAST**, i.e. (0,+1), (−1,0), (0,−1), (+1,0); missing neighbours are skipped
   (`Map.java:943-945`).
6. Distance helpers:
   - *case distance* = Manhattan `|Δx| + |Δy|` (`Pathfinding.java:26-28`); to a list of
     cells = minimum over the list (`Pathfinding.java:35-43`);
   - *distance²* = `Δx² + Δy²`, to a list = minimum (`Map.java:1040-1048`, `Map.java:1521-1523`).
7. Map occupancy is a per-cell entity slot. Moving an entity clears its old slot and writes
   the new one; removing (death) clears its slot and sets its cell to none
   (`Map.java:354-383`).

---

## 2. Random number generator and draw order

### 2.1 Generator

One generator per fight, owned by `State` (`State.java:106-133`). State `n` is a signed
64-bit integer, seeded with the 32-bit fight seed sign-extended (`State.java:1837-1840`).

`getDouble()`:
1. `n ← n · 1103515245 + 12345` with 64-bit two's-complement wrap-around.
2. `q ← n div 65536` (division truncating toward zero — `n` may be negative).
3. `r ← (q rem 32768) + 32768` (remainder has the sign of `q`, so `r ∈ [1, 65535]`).
4. Return `r / 65536` as a double, so the result lies in `[1/65536, 65535/65536]`.

`getInt(min, max)`: if `max − min + 1 ≤ 0` return 0 **without drawing**; otherwise
`min + trunc(getDouble() · (max − min + 1))` (`State.java:121-125`). `getLong` is the same
in 64 bits.

(The LeekScript `rand()` of an AI uses a *separate* generator per AI, seeded from the fight
seed and the entity fid (`Fight.java:204`); it never touches the fight generator.)

### 2.2 Draws caused by the actions in this document

Every draw below is one `getDouble()` on the fight generator. Order is exactly as listed.

**Weapon use / chip use** (after all validity checks pass):
1. **Critical roll** — `critical ⇔ getDouble() < agility / 1000.0` where agility is the
   caster's current agility (base + buffs) converted to double before dividing
   (`State.java:1545-1547`). Drawn once per successful use, even at 0 agility.
2. The `USE_WEAPON` / `USE_CHIP` action is logged (no draw).
3. **Critical-to-heal draws** — only if critical. For each weapon the caster *owns*
   (equipment list order, not only the equipped one), for each passive effect of that weapon
   in order: if it is `CRITICAL_TO_HEAL` (58) **and** the caster's life < max life *at that
   moment*, draw one `jet` and apply a raw heal with it (`State.java:1218`,
   `Entity.java:892-899`, `Entity.java:960-969`). Skipped entirely if the caster is dead. A
   first heal can fill life so that a second such passive does not draw.
4. **Attack jet** — inside attack application, after the area cells and target list are
   built and before any effect is applied: exactly one draw per use, even if nobody is in
   the area (`Attack.java:185`). This single `jet` is shared by every effect and every
   target of the use.
5. No other fight-RNG draw happens inside attack application in this version, **except**
   nested actions: forced movement (slide, teleport, permutation) can wake a plant, whose
   AI runs synchronously at that point and may itself use chips (each with its own draws
   1-4) (`State.java:1370`, `State.java:1389`, `State.java:1415-1416`, §12.7).

**Summon and resurrect**: draw 1 (critical) and draws 3 (critical-to-heal) only; **no
attack jet** — the attack-application routine is not used for them (`State.java:1449-1454`,
`State.java:1519-1524`).

**Set weapon, walking moves**: no draws (walking can still wake plants → nested draws).

**End of an entity's turn — propagation**: in `Entity.endTurn`, for each effect currently on
the entity (effect list order) whose propagation distance is > 0, draw one `jet` (even if
nobody is in range) and spread the effect (§9.6) (`Entity.java:1059-1073`).

**Other fight-RNG users** (outside this spec, listed so an implementation does not miss
them): map generation and spawn cells (`Map.java:156-159`, `Map.java:239`, `Map.java:499-512`),
obstacle count (`State.java:697`), start order (`StartOrder.java:77`), and the profanity
filter of `say()` which draws one `getInt(0,4)` per replaced letter (`Censorship.java:18-22`).

---

## 3. Range and launch types

### 3.1 `canUseAttack(casterCell, targetCell, attack)`

`= verifyRange(...) and verifyLoS(...)` (`Map.java:1423-1429`).

### 3.2 `verifyRange` (`Map.java:1431-1453`)

1. If either cell is none → false.
2. `dx = caster.x − target.x`, `dy = caster.y − target.y`, `dist = |dx| + |dy|`.
3. If `dist > maxRange` or `dist < minRange` → false.
4. If the two cells are the same cell → true (only reachable when `minRange = 0`).
5. Launch type is a 3-bit mask: bit 1 = *line* (dx = 0 or dy = 0), bit 2 = *diagonal*
   (|dx| = |dy|), bit 4 = *other* (neither). Reject when the cell's category bit is
   absent:
   - `dx = 0 or dy = 0` and bit 1 missing → false;
   - `|dx| = |dy|` and bit 2 missing → false;
   - `|dx| ≠ |dy|` and `dx ≠ 0` and `dy ≠ 0` and bit 4 missing → false.
6. Otherwise true.

Launch type codes (`Attack.java:41-47`):

| Code | Name | Bits | Allowed cells |
|---|---|---|---|
| 1 | LINE | 1 | same row/column |
| 2 | DIAGONAL | 2 | exact diagonals |
| 3 | STAR | 1+2 | line or diagonal |
| 4 | STAR_INVERTED | 4 | neither line nor diagonal |
| 5 | DIAGONAL_INVERTED | 1+4 | everything except diagonals |
| 6 | LINE_INVERTED | 2+4 | everything except lines |
| 7 | CIRCLE | 1+2+4 | everything |

The launch-type and range check never looks at obstacles or entities; that is LoS's job.
Note there is **no** "target must be walkable" check here; chips add one (§6.2), weapons do
not (§6.1).

### 3.3 Cast mask (used only by "cells from which I can cast" helpers)

`generateMask(launchType, min, max)` (`MaskAreaCell.java:7-28`):
1. If `min > max` → empty.
2. Half-size `len`: launch types 9 and 10 → `max`; else if bit 1 → `max`; else if bit 4 →
   `max − 1`; else `max div 2`.
3. For `i` from 0 to `2·len` (outer), `j` from 0 to `2·len` (inner): offset
   `(x, y) = (i − len, j − len)`; keep it if `min ≤ |x|+|y| ≤ max` and its category bit is
   set (line: x = 0 or y = 0; diagonal: |x| = |y|; other: (x,y) = (0,0) or (|x| ≠ |y| and
   x ≠ 0 and y ≠ 0)). Output order = x ascending, then y ascending.
   (0,0) is kept whenever `min = 0`, whatever the type.

**Open:** launch types 9/10 are special-cased in the mask but have no constant and no
meaning in `verifyRange` (they would behave as 1+8 / 2+8 there).

---

## 4. Line of sight

### 4.1 Entry point used by attacks (`Map.java:856-869`)

1. `ignored = [start]`.
2. If the attack's area is FIRST_IN_LINE (13): find the first entity cell from `start`
   toward `end` (§5.5 `firstEntity`, with the attack's min/max range); if found, add it to
   `ignored`.
3. Run the core algorithm with `ignored`.

### 4.2 Core algorithm (`Map.java:871-931`)

Inputs: `start`, `end`, `attack` (may be absent), `ignored` (list of cells).
1. If an attack is given and it does not need LoS → **true** immediately (no other check,
   not even map bounds). With no attack, LoS is always required.
2. `a = |start.y − end.y|`, `b = |start.x − end.x|`;
   `sx = −1 if start.x > end.x else +1`; `sy = +1 if start.y < end.y else −1`.
3. Build, for each *column* `p = 0..b` (x offset `p·sx`), a starting row `h_p` and a row
   count `n_p` (rows are y offsets in units of `sy`):
   - If `b = 0`: one column, `h_0 = 0`, `n_0 = a + 1`.
   - Else: `d = (a as double) / (b as double) / 2.0` (evaluate in that order).
     `h = 0`. For `i = 0..b−1`: `yv = 0.5 + (2i + 1)·d`;
     column `i` gets `h_i = h`, `n_i = ceil(yv − 0.00001) − h`;
     then `h = floor(yv + 0.00001)`.
     Last column `b`: `h_b = h`, `n_b = a + 1 − h`.
     (`ceil`/`floor` on doubles, results converted to int.)
4. Visit columns `p = 0..b` in order, and inside each the rows `k = 0..n_p−1` in order;
   the visited cell is `getCell(start.x + p·sx, start.y + (h_p + k)·sy)`:
   1. none (outside map) → **false**;
   2. not walkable (obstacle) → **false**;
   3. occupied by an entity:
      - if it is the start cell → keep going;
      - else if it is the end cell → **true** (return immediately);
      - else if it is in `ignored` → keep going;
      - else → **false**.
5. All cells visited without failing → **true**.

Consequences worth testing:
- The start and end cells themselves are checked for being obstacles (a target obstacle
  fails LoS); an entity on either is fine.
- Pure diagonals (`a = b`) visit only the diagonal cells (one row per column): two
  obstacles touching corners do not block.
- Straight lines (`a = 0` or `b = 0`) visit exactly the cells of the segment.
- The end cell is the last cell visited.

### 4.3 Other callers

- LeekScript `lineOfSight(start, end, ignore)` calls the core algorithm with no attack and
  the given ignore list (`FieldClass.java:274-310`).
- "Possible cast cells" (§4.4) calls the core algorithm with the caller's ignore list and
  **without** the start-cell or first-in-line additions of §4.1.

### 4.4 Possible cast cells for a target (`Map.java:1293-1346`)

Used by the LeekScript `getCellToUse*`/`moveTowardCellToUse*` family. `free(c)` = c is
available, or c is in the ignore list (`Map.java:1113-1121`).
1. If `target` is none → none. If `target` is not walkable → empty list.
2. Launch type exactly LINE (1):
   1. If `min = 0` and `free(target)` → add `target`.
   2. Four direction flags, all on. Directions in order (+1,0), (−1,0), (0,+1), (0,−1)
      (`Map.java:633`).
   3. For distance `i = 1..max` (outer), for each direction still on (inner): cell `c` =
      target + i·direction. If none → direction off. Else if the attack needs LoS and
      (`c` not free or `c` not walkable) → direction off (cell not added). Else if
      `i ≥ min` and `free(c)` → add `c`.
3. Any other launch type: for each offset of the cast mask (§3.3) in order: `c` = target +
   offset; skip if none or not free; skip if core LoS from `c` to `target` with the ignore
   list fails; else add `c`.

---

## 5. Areas

`area.getArea(map, launchCell, targetCell, caster)` returns an **ordered** list of cells;
order matters because it fixes the order in which targets are processed
(`Area.java:37`). The launch cell is the caster's cell at the time of the use. Area codes
(`Area.java:13-28`, factory `Area.java:47-79`):

| Code | Name | Kind |
|---|---|---|
| 1 | SINGLE_CELL (AREA_POINT) | target cell only |
| 2 | LASER_LINE | laser |
| 3 | CIRCLE_1 (= PLUS_1) | mask |
| 4 | CIRCLE_2 | mask |
| 5 | CIRCLE_3 | mask |
| 6 | PLUS_2 | mask |
| 7 | PLUS_3 | mask |
| 8 | X_1 | mask |
| 9 | X_2 | mask |
| 10 | X_3 | mask |
| 11 | SQUARE_1 | mask |
| 12 | SQUARE_2 | mask |
| 13 | FIRST_IN_LINE | first entity |
| 14 | ENEMIES | all enemies |
| 15 | ALLIES | all allies |
| 16 | PERPENDICULAR_LINE | across the blow, §5.8 |

### 5.1 Single cell (`AreaSingleCell.java:18-22`)

`[target]` — included even if it is an obstacle or empty.

### 5.2 Mask areas (`MaskArea.java:21-31`)

For each offset of the area's mask in order: `c = getCell(target.x + ox, target.y + oy)`;
skip if none or not walkable; else append. Empty walkable cells are included; the caster's
cell is included if covered.

Mask offsets, in order (`MaskAreaCell.java:30-134`):

- **Circle r** (codes 3,4,5 with r = 1,2,3): centre first, then rings `s = 1..r`; ring `s`
  is four runs of `s` cells: `(s−i, −i)`, then `(−i, −(s−i))`, then `(−(s−i), i)`, then
  `(i, s−i)`, each for `i = 0..s−1`.
  - r=1: (0,0) (1,0) (0,−1) (−1,0) (0,1)
  - r=2: r=1 + (2,0) (1,−1) (0,−2) (−1,−1) (−2,0) (−1,1) (0,2) (1,1)
  - r=3: r=2 + (3,0) (2,−1) (1,−2) (0,−3) (−1,−2) (−2,−1) (−3,0) (−2,1) (−1,2) (0,3) (1,2) (2,1)
- **Plus r** (6,7): centre, then for `s = 1..r`: (s,0) (0,−s) (−s,0) (0,s).
  - r=2: (0,0) (1,0) (0,−1) (−1,0) (0,1) (2,0) (0,−2) (−2,0) (0,2)
  - r=3: r=2 + (3,0) (0,−3) (−3,0) (0,3)
- **X r** (8,9,10): centre, then for `s = 1..r`: (s,−s) (−s,−s) (−s,s) (s,s).
- **Square r** (11,12): the circle-r mask first, then the corners: for `d = 0..r−1`, four
  runs for `i = 1..r−d`: `(r+1−i, −(d+i))`, `(−(d+i), −(r+1−i))`, `(−(r+1−i), d+i)`,
  `(d+i, r+1−i)`.
  - r=1: (0,0) (1,0) (0,−1) (−1,0) (0,1) (1,−1) (−1,−1) (−1,1) (1,1)
  - r=2: circle-2 (13 cells) + (2,−1) (1,−2) (−1,−2) (−2,−1) (−2,1) (−1,2) (1,2) (2,1)
    (2,−2) (−2,−2) (−2,2) (2,2)

### 5.3 Laser line (`AreaLaserLine.java:18-50`)

1. Direction: if launch.x = target.x → `(0, −1)` if launch.y > target.y else `(0, +1)`;
   else if launch.y = target.y → `(−1, 0)` if launch.x > target.x else `(+1, 0)`;
   else (not aligned) → **empty area**. (Launch = target gives direction (0,+1).)
2. For `i = minRange..maxRange` (the attack's range, **not** the target distance):
   `c = launch + i·direction`; stop if none; if the attack needs LoS and `c` is not
   walkable → stop; else append `c`.
3. So the laser extends past the target up to max range; entities never stop it; without
   LoS, obstacle cells are included and the line continues through them.

### 5.4 First in line (`AreaFirstInLine.java:19-26`)

`[firstEntity(launch, target, minRange, maxRange)]` if found, else empty.

### 5.5 `firstEntity(from, target, min, max)` (`Map.java:1349-1362`)

1. `dx = sign(target.x − from.x)`, `dy = sign(target.y − from.y)` (diagonal stepping if
   both non-zero).
2. `cur = from + (dx,dy)`, `range = 1`.
3. While `cur` exists, is walkable, and `range ≤ max`: if `range ≥ min` and an entity is on
   `cur` → return `cur`. Advance `cur` by `(dx,dy)`, `range += 1`.
4. Return none. (If `from = target`, `cur = from`: the caster's own cell can be returned.)

### 5.6 Enemies / Allies (`AreaEnemies.java:18-28`, `AreaAllies.java:18-32`)

1. If no caster is given (LeekScript area preview with a cast cell) → empty.
2. Iterate **all entities of the fight in fid order** (see note), keep those with a cell
   (alive) and team ≠ caster team (ENEMIES) or team = caster team (ALLIES, which includes
   the caster itself). Append their cells.
3. ALLIES only: if the caster's name is exactly `"graal"`, skip entities whose name
   contains `"crystal"`.

Note on order: the fight's entity registry is a Java `HashMap<Integer, Entity>` keyed by fid
(`State.java:180`). Fids are contiguous from 0, entities are never removed from the
registry during the fight (only after it, `Fight.java:250-255`, `State.java:1613-1621`),
and the table capacity always exceeds the largest key; for such keys the HashMap iterates in
**ascending fid**. Use ascending fid. **Open:** a different registry state (entities removed
mid-fight, > 65 535 entities) would change that order.

### 5.7 Area attenuation (`Attack.java:315-325`)

`power(targetCell, cell)`:
- LASER_LINE, FIRST_IN_LINE, ALLIES, ENEMIES → `1.0`;
- otherwise `1.0 − d · 0.2` in double arithmetic, `d` = Manhattan distance from the target
  cell (int, converted to double) — 1.0, 0.8, 0.6, 0.3999999999999999 (d=3),
  0.19999999999999996 (d=4). Compute literally as `1.0 − (d as f64) * 0.2`. Square
  corners are at d = 2 (square 1) and d = 3/4 (square 2).

The factor is computed per entity from the cell it stood on **when the area was
evaluated** (start of the use), not after forced moves.

### 5.8 Perpendicular line (`AreaPerpendicularLine.java:28-33`, generator `d5b387c`)

New in Leek Wars 3.07 with the leek saber. With `dx = |target.x − launch.x|` and
`dy = |target.y − launch.y|`, the offsets from the target cell, in order:

- `dx > dy` (blow along x): (0,0) (0,−1) (0,1);
- `dy > dx` (blow along y): (0,0) (−1,0) (1,0);
- `dx = dy` (exact diagonal, or oneself): (0,0) only.

Cells off the map or not walkable are skipped, as in §5.2. The attenuation is the usual one
(§5.7): 0.8 on both sides.

---

## 6. Using a weapon or a chip

### 6.1 Weapon — `State.useWeapon(launcher, targetCell)` (`State.java:1180-1227`)

Checks, in order (first failing one returns; nothing is consumed, nothing drawn, nothing
logged):

| # | Condition | Return |
|---|---|---|
| 1 | launcher may not act now (§6.5) | −1 `USE_INVALID_TARGET` |
| 2 | launcher has state AMPUTATED (13) | −8 `USE_INVALID_STATE` |
| 3 | no weapon equipped | −1 `USE_INVALID_TARGET` |
| 4 | weapon cost > current TP | −2 `USE_NOT_ENOUGH_TP` |
| 5 | weapon max uses ≠ −1 and uses this turn ≥ max uses | −7 `USE_MAX_USES` |
| 6 | `canUseAttack(launcherCell, target, weapon)` false (§3, §4) | −4 `USE_INVALID_POSITION` |

Then:
1. Critical roll (§2.2) → `result = 2 (USE_CRITICAL)` or `1 (USE_SUCCESS)`.
2. Log `USE_WEAPON [16, targetCell, result]`.
3. If critical: critical passives (critical-to-heal, §2.2 step 3).
4. Apply the attack on the target cell (§9).
5. Spend the weapon cost in TP; record one use of the weapon item id.
6. Return `result`.

Notes: no cooldown for weapons. No walkability check on the target cell: a weapon without
LoS can target an obstacle cell. Check 4 has no "cost > 0" guard, so with negative TP even
a 0-cost weapon fails.

LeekScript wrappers (`WeaponClass.java:26-58`): `useWeapon(entity)` returns −1 without
calling the engine unless the entity exists, is not the caller, and is alive; it then
targets that entity's cell. `useWeaponOnCell(cell)` returns −1 unless the cell exists and is
not the caller's own cell. After the call, if the caller died the AI is aborted.

### 6.2 Chip — `State.useChip(caster, targetCell, chip)` (`State.java:1234-1294`)

Reached through `Fight.useChip`, which first diverts **any chip having a SUMMON (14) effect
anywhere in its effect list** to the summon routine (§7) (`Fight.java:443-459`). For the
others, checks in order:

| # | Condition | Return |
|---|---|---|
| 1 | caster may not act now (§6.5) | −1 |
| 2 | chip cost > 0 **and** cost > current TP | −2 |
| 3 | chip on cooldown for the caster (§8) | −3 `USE_INVALID_COOLDOWN` |
| 4 | max uses ≠ −1 and uses this turn ≥ max uses | −7 |
| 5 | target cell not walkable, or `canUseAttack` false | −4 |
| 6 | chip has a TELEPORT (10) effect and target cell is not available | −1 |
| 7 | density block (below) | −8 |

Density block (`Attack.java:385-391`): only for chips with a TELEPORT or PERMUTATION (11)
effect. Blocked if the caster has state DENSE (6); otherwise blocked if the entity standing
on the target cell has DENSE **and** the chip has a PERMUTATION effect whose target filter
(§9.2, first PERMUTATION effect of the list) accepts that entity.

Then:
1. Critical roll → result 2 or 1.
2. Log `USE_CHIP [12, chipTemplateId, targetCell, result]`.
3. If critical: critical passives.
4. Apply the attack (§9).
5. If the chip's cooldown ≠ 0: set its cooldown (§8).
6. Spend the chip cost; record one use of the chip item id.
7. Return `result`.

Cooldown and TP are applied **after** the effects, even if the caster died during them.

LeekScript wrappers (`ChipClass.java:65-117`): the chip must be in the caster's chip set
(by item id), else −1 with a warning. `useChip(chip, entity)` also needs the entity to exist
and be alive and targets its cell; `useChipOnCell` needs the cell to exist. After the call,
a dead caster aborts the AI.

### 6.3 Return codes (`Attack.java:28-38`, `FightConstants.java:152-163`)

2 CRITICAL, 1 SUCCESS, 0 FAILED (never produced in this version), −1 INVALID_TARGET,
−2 NOT_ENOUGH_TP, −3 INVALID_COOLDOWN, −4 INVALID_POSITION, −5 TOO_MANY_SUMMONS,
−6 RESURRECT_INVALID_ENTITY, −7 MAX_USES, −8 INVALID_STATE.

### 6.4 States that gate actions

| State (ordinal) | Engine effect |
|---|---|
| AMPUTATED (13) | cannot equip (§6.6) nor use a weapon (−8); receiving it unequips the weapon (`EffectAddState.java:18-20`) |
| STERILE (12) | summon refused (−8), checked after the summon limit (§7) |
| DENSE (6) | teleport/permutation refused (−8) as described above |
| ROOTED (9) | cannot walk; cannot be pushed/attracted/repelled; *can* be permuted and *can* teleport itself |
| STATIC (11) | cannot walk; cannot be pushed/attracted/repelled; cannot be the *target* of a permutation |
| INVINCIBLE, UNHEALABLE | effect-level (other spec) |

**Open:** PACIFIST (4), HEAVY (5), MAGNETIZED (7), CHAINED (8), PETRIFIED (10) have no
engine check in this version; in particular nothing stops a PACIFIST entity from attacking.

### 6.5 Who may act (`State.java:627-630`)

An entity may act iff it is the current entity of the turn order, or it is the plant whose
awakening AI is currently running and it is still alive.

### 6.6 Equipping — `State.setWeapon(entity, weapon)` (`State.java:1160-1174`)

1. AMPUTATED → false. 2. TP ≤ 0 → false.
3. Equip, spend **1 TP**, log `SET_WEAPON [13, weaponTemplateId]`, return true.

No "already equipped" short-cut: re-equipping the same weapon still costs 1 TP and logs.
LeekScript `setWeapon(id)` (`EntityClass.java:331-354`) returns false (warning) if no weapon
template has that item id or if the entity does not own a weapon with that item id.

---

## 7. Summons

### 7.1 Checks — `State.summonEntity` (`State.java:1423-1491`)

| # | Condition | Return |
|---|---|---|
| 1 | caster may not act, or chip has no SUMMON effect | −1 |
| 2 | cost > current TP (no "cost > 0" guard) | −2 |
| 3 | on cooldown | −3 |
| 4 | `canUseAttack` false | −4 |
| 5 | target cell not available (obstacle or occupied) | −4 |
| 6 | caster's team has ≥ 8 **alive** summons (`State.java:97`, `Team.java:129`) | −5 |
| 7 | caster is STERILE | −8 |

Not checked for summons: max uses (and no use is recorded).

### 7.2 Sequence

1. Critical roll → result 2/1. 2. Log `USE_CHIP [12, chipTemplateId, cell, result]`.
3. If critical: critical passives.
4. Create the summon (§7.3).
5. Log `SUMMON [9, ownerFid, summonFid, cell, result]` (`ActionInvocation.java:13-29`).
6. Apply the template's permanent states: one infinite, irreducible ADD_STATE effect per
   state, in template order (logged as effect actions) (`Bulb.java:39-44`).
7. Colossus fights only: summon of team index 1 with a current multiplier > 0 gets the
   multiplier effect.
8. If chip cooldown ≠ 0: set cooldown (§8). 9. Spend the cost. 10. Return result.
11. After a positive result (`Fight.java:485-504`): the summon gets its AI and birth turn,
    then plant triggers run for its appearance (as if it entered from nowhere) and, if it is
    an awakening plant, entities already in its zone wake it.

The summon type is `(int) value1` of the chip's SUMMON effect (`State.java:1457`).

### 7.3 Creation (`State.java:1553-1587`, `BulbTemplate.java:132-161`)

1. `fid` = next fight id (shared counter, `State.java:1684-1688`); real id = `−fid`.
2. Stats from the summon template (each a `[min, max]` pair):
   `c = min(300, ownerLevel) / 300.0`; `m = 1.2` if critical else `1.0`;
   `stat = trunc((min + floor((max − min) · c)) · m)` (double arithmetic, truncating cast).
   Applied to life, strength, wisdom, agility, resistance, science, magic, TP, MP.
   Fixed: frequency 0, cores 1, RAM 6, skin = template id, hat 0, no metal, face 0.
   Life = max life = initial life = the life stat.
   Entity level = **the chip's level** (not the owner's).
3. Name: template name; an AI-given non-empty name replaces it, truncated to 20 UTF-16
   code units (`Bulb.java:84-86`).
4. Chips: the template's chips in template order, each added (keyed by chip item id) only
   while fewer than RAM (6) chips are held (`Entity.java:1308-1314`).
5. Team: owner's team, appended at the end of the team's entity list.
6. Registered in the fight registry under its fid.
7. **Turn order**: inserted immediately after the owner in the current order list; if the
   owner is not in the order list it is not inserted at all (`Order.java:30-35`). Hence it
   plays later in the current round, right after its owner; several summons cast in one
   turn play in **reverse** cast order (each new one goes directly after the owner).
   **Open:** insertion does not adjust the current position; if the owner is not the
   current entity (e.g. a summon cast during a plant awakening) and sits before it, the
   current entity pointer would shift.
8. Initial cooldowns (`State.java:1599-1611`): `turn` = current round number. For each chip
   template of the game in ascending item id: skip team-cooldown chips and chips with
   `initialCooldown < turn`; otherwise set the summon's own cooldown to
   `initialCooldown + 2 − turn`.
9. Placed on the target cell; added to the fight header's entity list with its critical
   flag and owner (`Actions.java:89-133`) — not an action.

### 7.4 Resurrection — `State.resurrectEntity` (`State.java:1493-1543`)

LeekScript `resurrect(entity, cell[, chip])` (`ChipClass.java:288-321`): cell must exist
(−1); entity must exist and be dead (−6); chip must be held (−1). Default chip: RESURRECTION
(84), or AWAKENING (415) if only that one is held. Engine checks, in order: may act (−1);
cost > TP (−2); `canUseAttack` (−4); cooldown (−3); chip lacks RESURRECT effect or cell not
available or entity not dead (−1); entity is a summon and its team has ≥ 8 alive summons
(−5). No max-uses check, no use recorded.

Sequence: critical roll; log `USE_CHIP`; critical passives; then (`State.java:1623-1641`):
1. Turn-order slot: if the entity's summoner is in the order list, right after it;
   otherwise before the first entity that followed it in the initial order and is alive
   (index of that entity in the current order); otherwise at the end. Inserting at or
   before the current position advances the current position by one (`Order.java:37-44`).
2. Life: AWAKENING → life = current max life. Otherwise
   `max = max(10, round(max · 0.5 · f))` with `f = 1.3` if critical else 1, and
   `life = max div 2`. TP/MP/item uses reset.
3. Placed on the cell; log `RESURRECT [105, casterFid, targetFid, cell, life, maxLife]`.
4. Permanent template states, then fight-entry start effects re-applied.
5. Cooldown if ≠ 0. 6. If chip id = 415 and result > 0: ADD_STATE INVINCIBLE (3) with
   turns −1, irreducible, stackable (`State.java:1536-1538`). 7. Spend cost.

**Open:** the AWAKENING invincibility is created with duration −1 (infinite) while the
comment speaks of a short invulnerability; confirm against real fights.
**Open:** a resurrect chip used through `useChip` (not `resurrect`) goes through §6.2 and
§9 where the RESURRECT effect does nothing: TP and cooldown are spent for nothing.

---

## 8. Cooldowns and per-turn uses

- Entity cooldowns: map chip item id → remaining count. Team cooldowns (chips flagged
  team-cooldown): same map on the team (`State.java:1695-1728`).
- Setting a cooldown `c`: stored as `c`, or as 66 (`MAX_TURNS + 2`) when `c = −1`
  (`Entity.java:1317-1320`, `Team.java:106-110`).
- On cooldown ⇔ an entry exists for that chip.
- Entity cooldowns tick at the start of the entity's own turn (not for awakening plants,
  which tick once per awakening instead): every entry with value ≤ 1 is removed, others
  decrease by 1 (`Entity.java:1005-1007`, `Entity.java:1296-1306`, `State.java:1070`).
- Team cooldowns tick when the turn order wraps to a new round (and the fight is not over)
  (`State.java:1118-1143`).
- Fight start (`State.java:713-722`): for every chip template with `initialCooldown > 0`
  (ascending item id), for every entity of every team, set cooldown
  `initialCooldown + 1` (team-cooldown chips go to the team map). Summons: §7.3 step 8.
- Item uses: per-entity count by item id, incremented after each weapon/chip use
  (§6.1, §6.2), cleared at the end of the entity's turn (`Entity.java:1057`,
  `Entity.java:1628-1634`).

---

## 9. Attack application — `Attack.applyOnCell(state, caster, target, critical)`

(`Attack.java:164-282`). Precondition: range/LoS already validated.

### 9.1 Target collection

1. `cells` = area cells (§5) with launch cell = caster's current cell.
2. For each cell in order: if an alive entity is on it, append it to `targets` and record
   `aoe[fid] = power(target, cell)` (§5.7).
3. Draw `jet` (§2.2 step 4).
4. `previousTotal = 0`, `propagate = 0`, `affected = []` (statistics only).

### 9.2 Target filter `accepts(targetsMask, caster, e)` (`Attack.java:284-312`)

Reject if any of: mask lacks ENEMIES (1) and e is on another team; lacks ALLIES (2) and e is
on the caster's team (the caster counts as an ally); lacks CASTER (4) and e is the caster;
lacks NON_SUMMONS (8) and e is not a summon; lacks SUMMONS (16) and e is a summon.

### 9.3 Per-effect loop

For each effect parameter `(type, value1, value2, turns, targetsMask, modifiers)` in the
item's order:

1. If the caster is dead → skip this effect (and therefore all the following ones).
2. **Forced-movement pre-step** (positions update immediately, one entity at a time, in
   `targets` order; entities that are dead or have no cell are skipped; **no target filter
   is applied** here):
   - ATTRACT (46): destination = attract cell (§10.1) from the entity's current cell toward
     the target cell; slide (§10.4).
   - PUSH (51): destination = push cell (§10.2); slide.
   - REPEL (53): `dist = (int) round(value1 · (1.3 if critical else 1.0))`; for every entity
     except the caster: destination = repel cell (§10.3) away from the caster's cell; slide.
3. Then by type:
   - **TELEPORT (10)**: move the caster to the target cell (§10.5). Nothing else.
   - **PROPAGATION (43)**: `propagate = (int) value1`. Nothing else (`previousTotal` unchanged).
   - **Anything else** (including ATTRACT/PUSH/REPEL, which therefore also go through
     here after moving): generic application below.
4. Generic application:
   1. `onCaster = modifiers & 4`, `stackable = modifiers & 1`,
      `multiplied = modifiers & 2`, `notReplaceable = modifiers & 8`.
   2. `effTargets` = entities of `targets`, in order, that are alive, pass the filter,
      are not the caster when `onCaster`, and — when `notReplaceable` — do not already carry
      any effect from this item id (`Entity.java:1076-1081`).
   3. `count = |effTargets|` if `multiplied` else 1.
   4. If not `onCaster`: for each `e` in `effTargets`, `total += createEffect(type, turns,
      aoe[e.fid], value1, value2, critical, target=e, caster, attack, jet, stackable,
      previousTotal, count, propagate, modifiers)`.
   5. If `onCaster`: one `createEffect` on the caster with `aoe = 1`, same other arguments
      (including `count`, which can be 0 when `multiplied` and nobody qualified). Its return
      value is **not** added to `total`.
   6. `previousTotal = total` (so 0 after an on-caster effect, after ATTRACT/PUSH/REPEL,
      and after any effect that hit nobody).

Consequences: the area is evaluated once; entities moved into it by an earlier effect are
not added, entities moved out remain targets with their original `aoe`. A target killed by
an earlier effect of the same use is skipped by later effects.

### 9.4 Effect creation contract (`Effect.java:207-287`)

(Formulas per effect type live in the effects spec; this is the shared wrapper.)
1. Unknown or class-less type id (33-36, 43, 50, 55, 56, 58, 63) → returns 0, nothing
   happens.
2. `criticalPower = 1.3` if critical else 1.0; erosion rate 0.10 for POISON else 0.05,
   +0.10 if critical.
3. `stacks = stackable and type ≠ ADD_STATE (59)`.
4. If `turns ≠ 0` and not `stacks`: remove from the target the **first** existing effect
   with the same type and the same item id (both item-less also match) — no log action.
5. Compute the effect (`apply`), which sets its integer `value` and may log immediate
   actions (damage, heal…).
6. If `value > 0` and type ≠ ADD_STATE: look for an existing effect on the target with the
   same item id, same type, same `turns` and same caster; if found, merge (add `value`),
   log `STACK_EFFECT [14, existingLogId, value]`, return `value`.
7. If `turns ≠ 0` and `value > 0`: attach to target and caster, log `ADD_WEAPON_EFFECT`
   (301) or `ADD_CHIP_EFFECT` (302) (item-less effects log as chip with item 0):
   `[code, itemId, effectLogId, casterFid, targetFid, type, value, turns]` plus `modifiers`
   only when non-zero (`ActionAddEffect.java:47-61`). `effectLogId` is a fight-wide counter
   starting at 0.
8. Return `value`.

### 9.5 Teleport and permutation inside effects

- TELEPORT is handled in §9.3 step 3 only; its target cell was checked available before the
  cast (§6.2 check 6).
- PERMUTATION (11) goes through the generic branch; for each filtered target its
  computation swaps caster and target (§10.6); its value is 0 so no effect is attached.

### 9.6 Propagation at end of turn (`Entity.java:1059-1073`)

When an entity ends its turn, for each effect it carries with `propagate > 0` (list order):
1. Draw `jet`.
2. The item's effect #0 is taken as the propagation parameters and effect #1 as the
   original effect.
3. For each entity within Manhattan distance ≤ `propagate` of this entity (fight registry
   order = ascending fid, excluding itself and dead entities): skip if the propagation
   parameters are NOT_REPLACEABLE and the entity already has an effect from this item;
   else `createEffect(same type, original.turns, aoe 1, original.value1, original.value2,
   the carried effect's critical flag, target = that entity, caster = original caster,
   attack, jet, stackable = propagation params' STACKABLE bit, previousTotal 0,
   targetCount 0, propagate, carried modifiers)`.

**Open:** `targetCount` 0 zeroes any formula that multiplies by it (damage, heal, raw heal,
debuff, raw TP/MP); propagated effects are in practice poisons-like, verify per item.

### 9.7 Target previews (LeekScript `getWeaponTargets` / `getChipTargets`)

`Attack.java:121-159`: area from the caster's cell; entities on area cells; then for each
effect (outer) and each entity (inner): skip dead or filtered-out, append if new; after each
effect, if it has ON_CASTER append the caster if new. No NOT_REPLACEABLE or "on-caster
excludes caster" logic, no attenuation.

---

## 10. Forced movement

All destinations are computed from the entity's **current** cell at the time of its move.
`sign` is −1/0/+1. "Next" = current + (dx,dy).

### 10.1 Attract destination (`Map.java:1402-1420`)

`(cdx,cdy) = sign(entity − caster)`, `(dx,dy) = sign(target − entity)`. If
`cdx ≠ −dx` or `cdy ≠ −dy` → stay. Otherwise walk from the entity toward the target: while
not at the target, if next is not available stop at current, else advance. Result = last
cell reached (the target at most).

### 10.2 Push destination (`Map.java:1364-1382`)

Same with the condition `cdx = dx` and `cdy = dy` (the entity lies between caster and
target); walks toward the target, stops before the first unavailable cell.

**Open:** in both, if the walk is diagonal and misses the target it can leave the map; Java
would crash (null cell). Valid items use aligned areas, so this should not occur.

### 10.3 Repel destination (`Map.java:1389-1400`)

`(dx,dy) = sign(entity − caster)`; if both 0 → stay. Up to `distance` steps: stop when
next is none or not available; else advance.

### 10.4 Slide (`State.java:1373-1391`)

1. Entity STATIC or ROOTED → nothing happens.
2. If destination = current cell → nothing.
3. Move on the map. (The generator also runs an A\* from start to destination with both
   cells ignored, for statistics only; it increments the map's searched-cell counter, see
   §11.2.)
4. The moved entity's "moved by someone else" passives fire (MOVED_TO_MP on its weapons) if
   the mover is not itself (`Entity.java:873-881`).
5. Plant triggers along the line (§12.7).
No log action: the client derives slides from the effect.

### 10.5 Teleport (`State.java:1357-1371`)

Move the caster to the cell — **no** ROOTED/STATIC check. Moved-passives do not fire (mover
is itself). Plant triggers from old to new cell. No log action.

### 10.6 Permutation (`State.java:1393-1417`)

1. Target STATIC → nothing. (Caster state is not checked; ROOTED does not block.)
2. If either has no cell → nothing.
3. Swap the two cells. Target's moved-passives fire (moved by caster).
4. Plant triggers: caster (old → new), then target (old → new). No log action.

---

## 11. Walking and pathfinding

### 11.1 Walking a path — `State.moveEntity(entity, path)` (`State.java:1296-1345`)

`path` = cells after the start, in order (start excluded). Returns MP used.
1. STATIC or ROOTED → 0 (nothing logged or spent).
2. Empty path → 0. `|path| > current MP` → 0.
3. Spend `|path|` MP up front (`Entity.java:1395-1398`).
4. `plants` = alive awakening plants with a cell, other than the mover (none during an
   awakening).
5. Split into segments: `done = 0`; for `i = 0..|path|−1`, with `from` = previous cell
   (start for `i = 0`) and `to = path[i]`: continue unless `i` is the last index **or** the
   step `from → to` enters the zone of a plant from `plants` (case distance from `to` ≤ zone
   and from `from` > zone) that this mover has not already woken this turn. At a cut:
   1. Log `MOVE [10, entityFid, lastCellOfSegment, [segment cells]]` for `path[done..=i]`.
   2. Move the entity on the map to `to`; `done = i + 1`.
   3. Plant triggers for the step `from → to` (§12.7).
   4. If the mover died (plant damage) → return `done` (remaining MP stay spent).
6. Return `|path|`.

No path validation happens here (adjacency, walkability, occupancy): callers always pass
engine-computed paths. Without awakening plants a move is exactly one `MOVE` action.

### 11.2 A\* — `getAStarPath(start, ends, ignore)` (`Map.java:1139-1257`)

Returns the cells after `start` up to an end cell, or none.
1. Return none if `start` is none, `ends` is empty, or `start` ∈ `ends`.
2. Fresh search state: every cell unvisited/open.
3. Heap of (cell, weight) — integer weights; exact algorithm below. Push `start` with cost
   0, weight 0, marked visited.
4. Loop while the heap is non-empty:
   1. Pop `u`. If `u` is already closed, discard (stale entry). Close `u`;
      `searchedCells += 1`.
   2. If `u` ∈ `ends`: build the path by following parents from `u` back, taking exactly
      `cost(u)` cells (so `start` excluded), reversed. If its last cell holds an entity and
      that cell is not in `ignore`, drop the last cell (the result may become an empty list,
      which is not "none"). Return it.
   3. For each neighbour `c` of `u` in the order S, W, N, E (§1.5): skip if none, closed, or
      not walkable; if `c` holds an entity, skip unless `c` ∈ `ignore` or `c` ∈ `ends`.
      If `c` is unvisited, or `cost(u) + 1 < cost(c)`: `cost(c) = cost(u) + 1`,
      `parent(c) = u`, mark visited, push `(c, cost(c) + h(c))` with `h(c)` = minimum
      Manhattan distance from `c` to the cells of `ends`.
5. Heap exhausted → none.

Heap (a transcription of `java.util.PriorityQueue` order on int weights):
- **push(cell, w)**: `k` = size; while `k > 0`: `p = (k − 1) div 2`; if `w ≥ weight[p]`
  stop; else move slot `p` into slot `k`, `k = p`. Put (cell, w) in slot `k`; size += 1.
- **pop()**: result = slot 0; size −= 1; `x` = slot `size` (the last). If `size > 0`:
  `k = 0`, `half = size div 2`; while `k < half`: `child = 2k + 1`; if `child + 1 < size` and
  `weight[child] > weight[child + 1]` then `child += 1`; if `weight(x) ≤ weight[child]`
  stop; else move slot `child` into slot `k`, `k = child`. Put `x` in slot `k`.

Ties therefore resolve by heap position, not insertion order; reproduce the heap exactly.
Membership tests (`ends`, `ignore`) are by cell identity.

`searchedCells` is a map-wide counter used by LeekScript to bill path searches
(`FightClass.java:561-569`, `FieldClass.java:47-53`); count one per closed (non-stale) pop.

`getPathBetween(a, b, ignore)` = A\* with `ends = [b]` (`Map.java:756-775`); used by
LeekScript `getPath`/`getPathLength` (which return an empty path/0 for `a = b` before
searching).

### 11.3 Other searches

- **Reachable cells** (`Map.java:1267-1291`): BFS from `start` (neighbour order S,W,N,E)
  through walkable cells that are empty or in `ignore`; stops as soon as all wanted cells
  are reached; returns the wanted cells that were reached, in the wanted list's order. Does
  not count searched cells.
- **Closest reachable cell toward an obstacle** (`Map.java:1461-1515`):
  1. `best` = case distance(from, target).
  2. `floor` = smallest `r` in `1..best−1` such that some cell at case distance exactly `r`
     from `target` is available and in the same connected component as `from` (ring
     scan: `dx` from −r to r, cell `(dx, r−|dx|)` then, if that dy ≠ 0, `(dx, −(r−|dx|))`);
     `best` if none.
  3. If `best ≤ floor` → none.
  4. BFS from `from` over available cells (order S,W,N,E), counting a searched cell per
     dequeued cell, while `best > floor`: each newly discovered cell with distance to target
     `< best` becomes the goal and lowers `best`.
  5. No goal → none; else path from `from` (excluded) to the goal.
- **Path away** (`Map.java:1006-1038`): `cur` = distance² from start to the bad-cell list.
  Candidates: circle mask offsets from radius 1 to `maxDistance` (§5.2 ring order) around
  the start, available cells only, whose distance² to the bad cells is `> cur`. Stable sort
  by distance² descending. Return the A\* path (no ignore list) to the first candidate whose
  path exists and has length ≤ `maxDistance`; none otherwise.
- **Path toward a line** (`Map.java:947-971`): `(dx,dy) = sign(c2 − c1)`; both 0 → none.
  Line cells: `c1`, then `c1 + k·(dx,dy)` for k = 1, 2… until off-map, then
  `c1 − k·(dx,dy)` for k = 1, 2… until off-map (obstacles included). A\* from start to that
  list.

### 11.4 Movement functions (LeekScript layer → engine)

`pm` = requested MP (−1 → current MP), clamped to current MP; `pm ≤ 0` → 0 without
searching. Then:
- `moveToward(entity)`: target must exist and be alive; A\* to its cell with no ignore list;
  walk the first `min(pm, |path|)` cells (`State.java:1919-1936`). Ends adjacent to the
  target (the occupied end cell is dropped).
- `moveTowardCell(cell)`: needs a mover cell, existing cell ≠ mover's cell; walkable target
  → A\*; obstacle target → closest reachable cell search (§11.3); walk the first
  `min(pm, |path|)` cells (`State.java:1942-1963`).
- `moveTowardEntities/Leeks(list)`: alive listed entities' cells as `ends`; A\*; walk first
  `min(pm, |path|)` (`FightClass.java:630-653`). `moveTowardCells` same with existing cells
  (`FightClass.java:659-682`).
- `moveAwayFrom*(…)`: path-away with `maxDistance = pm`; walk the whole path
  (`FightClass.java:696-814`). `moveAwayFromLine` uses the same line construction as §11.3
  then path-away (`Map.java:973-1004`).
- `moveTowardLine`: path toward the line, truncated to `pm` (`FightClass.java:855-880`).

---

## 12. Log actions (summary)

Format `[code, args…]`, entities as fids, cells as ids. Our table:
`leekwars-core/docs/fightlog.md`.

| Trigger | Action and arguments | When |
|---|---|---|
| set weapon | `[13, weaponTemplateId]` | after the TP is spent |
| weapon use | `[16, targetCell, result]` | after the critical roll, before critical passives and all effects |
| chip use | `[12, chipTemplateId, targetCell, result]` | same position |
| summon | `[12, chipTemplateId, cell, result]` then `[9, ownerFid, summonFid, cell, result]` | USE_CHIP before critical passives; SUMMON after creation, before permanent-state effects |
| resurrect | `[12, …]` then `[105, casterFid, targetFid, cell, life, maxLife]` | RESURRECT after placement, before re-applied states/start effects |
| walk | `[10, entityFid, endCell, [cells]]` per segment | before the map move of that segment |
| slide/teleport/permutation | none | — |
| new effect | `[301 or 302, itemId, effectLogId, casterFid, targetFid, type, value, turns(, modifiers≠0)]` | §9.4 |
| stacked effect | `[14, effectLogId, addedValue]` | §9.4 |
| KILL effect | `[11, targetFid, targetFid]` | before the damage |
| death | `[5, deadFid(, killerFid)]` | when life reaches 0 |

Notes:
- **Open/quirk:** the KILL action's first argument is the *target* fid, not the caster
  (`ActionKill.java:13`). Our table calls it "caster" — reproduce the generator.
- `fightlog.md` describes SET_WEAPON as the "weapon item"; the generator logs the weapon
  **template** id, and USE_CHIP the chip **template** id, while ADD_*_EFFECT uses the item
  id.
- Critical passives log their heal between the USE_* action and the first effect action.
- USE_CHIP/SAY do not name the acting entity; the client infers it from the last
  `ENTITY_TURN` or `PLANT_AWAKE` (`State.java:1077-1081`).

---

## 12.7 Plant triggers (used by every move; referenced as §12.7)

(`State.java:939-1110`) An entity *enters* a plant's zone on a step `from → to` if
case distance(`to`, plant) ≤ zone and (`from` is none or case distance(`from`, plant) >
zone). On entry, unless an awakening is already running, every alive awakening plant
(registry/team concatenation order: teams in index order, each team's list order, alive
only) other than the mover that is entered gets woken, at most once per mover per mover's
turn: its cooldowns tick, its TP refill, `PLANT_AWAKE` is logged, its AI runs with the mover
as argument, then `PLANT_ASLEEP` is logged. Slides check each cell of the straight line
step by step (if the line does not land exactly on the destination, only the final step is
checked). A new summon is checked as entering from nowhere, and a new awakening plant is
woken by every entity already in its zone.

---

## 13. Java numeric semantics to reproduce

- `Math.round(x)` = `floor(x + 0.5)` computed **exactly** (ties go toward +∞: 2.5 → 3,
  −2.5 → −2), NaN → 0, saturating to the 64-bit range; the result is then cast to int.
  Rust's `f64::round` rounds ties away from zero (−2.5 → −3) and the naive `(x+0.5).floor()`
  is wrong for 0.49999999999999994; implement it as: `r = x.round()`; if `x < 0` and
  `x − x.trunc() == −0.5` then `r = x.trunc()`.
- `(int) d` / `(long) d` on a double: truncation toward zero, NaN → 0, saturating — Rust
  `as i32`/`as i64` match.
- Integer `/` truncates toward zero and `%` takes the dividend's sign — Rust `/` and `%` on
  signed integers match. Use them for cell coordinates and the RNG.
- `int` overflow wraps silently in Java; the RNG relies on 64-bit wrap
  (`wrapping_mul`/`wrapping_add`).
- Mixed int/double expressions promote to double at the operator; keep the Java evaluation
  order (left to right) for every floating expression quoted here, e.g.
  `(double) a / (double) b / 2.0`, `1.0 − d·0.2`, `agility as f64 / 1000.0`,
  `(min + floor((max − min)·c))·m`.
- `(int) Math.signum(i)` on an int gives −1, 0, 1.
- `Math.ceil`/`Math.floor` behave as IEEE `ceil`/`floor`.

---

## 14. Open points (collected)

1. PACIFIST, HEAVY, MAGNETIZED, CHAINED, PETRIFIED states have no engine effect (§6.4).
2. Launch types 9/10 appear only in the cast-mask helper (§3.3).
3. Entity registry iteration order assumed ascending fid (§5.6).
4. Summon inserted into the order without adjusting the current position (§7.3 step 7).
5. AWAKENING resurrection invincibility has infinite duration (§7.4).
6. Resurrect chip through `useChip` does nothing but costs (§7.4).
7. Propagated effects get `targetCount = 0` (§9.6).
8. Attract/push walks could leave the map for non-aligned geometry (§10.2).
9. If an earlier effect moves someone onto a teleport destination, the teleport overwrites
   the cell's occupant slot (state becomes inconsistent in Java) — a teleport chip whose
   effects move others before teleporting would expose this (§9.3, §10.5).
10. KILL action logs the target fid twice (§12).
11. `fightlog.md` names the SET_WEAPON argument "weapon item"; it is the template id (§12).
