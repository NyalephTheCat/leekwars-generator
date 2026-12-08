# Fight setup

Everything here draws from the fight's random generator; the order of draws is part of the
rules (an extra or missing draw shifts every later one).

## Random generator

A 64-bit linear congruential generator with Java `long` semantics:
`n ← n·1103515245 + 12345` (wrapping), value `((n / 65536) mod 32768 + 32768) / 65536`
(division and remainder truncate toward zero), so a value lies strictly between 0 and 1.
`int(min, max) = min + ⌊value · (max − min + 1)⌋`, nothing drawn if the range is empty. The
generator is seeded with the fight's 32-bit seed. AIs have separate generators.

## Map

The map is a diamond of 613 cells (18 × 18 parameters) with square-grid coordinates; distance
is the Manhattan distance. A random map is drawn as follows:

1. Obstacle count: `int(30, 80)`.
2. For each obstacle: a cell `int(0, 613)` (613 gives no cell). If the cell is free: a size
   `int(1, 2)` and a kind `int(0, 2)`. A size-2 obstacle also takes the east, south and
   south-east cells if they are free, otherwise it becomes size 1.
3. Entities are placed team by team, in insertion (fight id) order:
   - two-sided fights: team 0 in the left quarter, other teams in the right quarter
     (`y = int(0, 17)`, `x = int(0, 4)`, cell `y·35 + (part − 1)·18/4 + x`), retried while
     the cell is taken;
   - battle royale: any free cell;
   - chests: a cell about as far from team 0 as from team 1 (closest members, difference
     below 2), drawn among such cells; in chest hunts, within distance 3 of the centre, and
     players at distance 12 or more;
   - a turret clears the obstacles anchored within a square of radius 5.
4. If the placed entities are not all in the same connected component, the whole map is drawn
   again (up to 63 attempts).
5. Theme: `int(0, 4)`, always drawn; test fights then use −1, tournaments 5.

The log lists obstacle anchors only, with their size; the kind is drawn but not logged.

## Start order

Each team is sorted by frequency (highest first). A team weighs
`1 / (1 + 10^((Σf − f)/100))` with `f` its best frequency and `Σf` the sum over teams; one draw
per team picks among the remaining teams (weights renormalised). Entities then alternate: the
first of each team in drawn order, then the second, and so on.

If a `beforeFight()` hook changed a frequency (a loadout change), the order is drawn again
with the new frequencies: the first draw's values are consumed and lost.
