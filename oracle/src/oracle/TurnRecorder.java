package oracle;

import java.util.ArrayList;
import java.util.List;

import com.leekwars.generator.fight.Fight;
import com.leekwars.generator.state.Entity;
import com.leekwars.generator.test.LocalTrophyManager;

/**
 * Upstream's local statistics manager (it fills the log's `ops`), plus the operations of every
 * AI run: one entry per turn of an entity (and per plant awakening), in execution order.
 */
final class TurnRecorder extends LocalTrophyManager {

	/** One AI run: fight turn, entity fight id, operations. */
	record Run(int turn, int entity, long operations) {}

	private final List<Run> runs = new ArrayList<>();
	private Fight fight;

	@Override
	public void setGeneratorFight(Fight fight) {
		this.fight = fight;
		super.setGeneratorFight(fight);
	}

	@Override
	public void addTimes(Entity entity, long time, long operations) {
		runs.add(new Run(fight != null ? fight.getTurn() : 0, entity.getFId(), operations));
		super.addTimes(entity, time, operations);
	}

	List<Run> runs() {
		return runs;
	}

	Fight fight() {
		return fight;
	}
}
