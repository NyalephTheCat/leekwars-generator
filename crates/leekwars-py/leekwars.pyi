"""Leek Wars fight generator (unofficial): scenario fights with LeekScript AIs, replay checks.

Scenarios use the generator's scenario format (``oracle/README.md``); results are exactly those
of the Rust crate ``leekwars-scenario``.
"""

from os import PathLike
from typing import Any, Dict, List, Optional, Union

Json = Union[str, Dict[str, Any]]
"""A JSON object, or its text."""

class LeekWarsError(Exception):
    """Game data could not be loaded."""

class GameData:
    """Game data: the engine's catalog of weapons, chips and summons.

    Immutable; share one between fights and threads.
    """

    @staticmethod
    def from_json(data: Union[str, bytes, Dict[str, Any]]) -> "GameData":
        """Game data in the site's ``data/get-all`` format. Raises ``ValueError``."""
    @staticmethod
    def from_snapshot(path: Union[str, "PathLike[str]"]) -> "GameData":
        """Game data of a snapshot directory (holding ``snapshot.toml``), or of the latest
        snapshot of a directory of snapshots. Raises ``LeekWarsError``."""

def run_fight(data: GameData, scenario: Json, *, jit: bool = False) -> Dict[str, Any]:
    """Plays a scenario with the GIL released.

    Returns ``record`` (``fight/get`` format), ``winner`` (engine team, -1 draw), ``duration``,
    ``fight_ids`` (leek id -> fight id), ``ai_logs`` (by fight id), ``turn_ops`` (``[turn, fight
    id, operations]`` per AI run), ``registers`` (by leek id) and the scenario's ``id``.
    ``jit``: run the AIs compiled (same results). Raises ``ValueError`` for a bad scenario.
    """

def run_fight_json(data: GameData, scenario: Json, *, jit: bool = False) -> str:
    """:func:`run_fight` returning the result's JSON text."""

def run_fights(
    data: GameData,
    scenarios: List[Json],
    *,
    threads: Optional[int] = None,
    jit: bool = False,
) -> List[Dict[str, Any]]:
    """Plays scenarios in parallel on ``threads`` threads (default: available parallelism),
    the GIL released. Results in order; the first bad scenario raises ``ValueError``."""

def run_fights_json(
    data: GameData,
    scenarios: List[Json],
    *,
    threads: Optional[int] = None,
    jit: bool = False,
) -> List[str]:
    """:func:`run_fights` returning JSON texts."""

def replay_check(data: GameData, record: Json) -> Dict[str, Any]:
    """Replays a fight record (``fight/get`` format) through the engine.

    Returns ``{"ok": bool, "actions": int, "divergence": str | None}``.
    """

def version() -> str:
    """The generator's version."""
