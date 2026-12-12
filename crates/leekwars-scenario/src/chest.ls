// Chest AI of leekwars-scenario (unofficial), rebuilt from the chests' turns in real fight
// records: a chest never moves; at full life it waits; once hurt it heals itself whenever it
// can, shields itself below 60 % of its life, then hits the nearest entity its rockfall
// (5-7 cells) and its rock (2-6 cells) can reach. Every other entity is its enemy.
var me = getEntity();
var chips = getChips();
var life = getLife();
var total = getTotalLife();

if (life < total) {
	var low = life < total * 0.6;
	if (low && inArray(chips, CHIP_REGENERATION)) useChip(CHIP_REGENERATION, me);
	if (inArray(chips, CHIP_REMISSION)) useChip(CHIP_REMISSION, me);
	if (inArray(chips, CHIP_CURE)) useChip(CHIP_CURE, me);
	if (low && inArray(chips, CHIP_FORTRESS)) useChip(CHIP_FORTRESS, me);
	if (low && inArray(chips, CHIP_SHIELD)) useChip(CHIP_SHIELD, me);
	for (var chip in [CHIP_ROCKFALL, CHIP_ROCK]) {
		if (!inArray(chips, chip)) continue;
		var target = null;
		var best = 0;
		for (var e in getAliveEnemies()) {
			if (!canUseChip(chip, e)) continue;
			var d = getCellDistance(getCell(), getCell(e));
			if (target === null || d < best) {
				target = e;
				best = d;
			}
		}
		if (target !== null) useChip(chip, target);
	}
}
