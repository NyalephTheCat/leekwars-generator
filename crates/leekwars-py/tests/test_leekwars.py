"""Smoke and exactness tests of the `leekwars` module (build it first: `maturin develop`).

The expected results are the golden files of `leekwars-scenario`, which its Rust tests check
against the Rust API: the binding must produce the same bytes.
"""

import hashlib
import json
import os
import pathlib

import pytest

import leekwars

CRATES = pathlib.Path(__file__).resolve().parents[2]
FIXTURES = CRATES / "leekwars-scenario" / "tests" / "fixtures"
GAME_DATA = CRATES / "leekwars-replay" / "tests" / "fixtures" / "game-data.json"
VERDANT = pathlib.Path(
    os.environ.get("LEEKWARS_VERDANT", CRATES.parents[1] / "old" / "ls-ai" / "verdant")
)


@pytest.fixture(scope="module")
def data():
    return leekwars.GameData.from_json(GAME_DATA.read_bytes())


def duel_text():
    return (FIXTURES / "duel.json").read_text()


def golden_text():
    return (FIXTURES / "duel.result.json").read_text()


def test_json_output_is_the_rust_output(data):
    assert leekwars.run_fight_json(data, duel_text()) == golden_text()


def test_dict_in_dict_out(data):
    result = leekwars.run_fight(data, json.loads(duel_text()))
    assert result == json.loads(golden_text())
    assert result["record"]["data"]["actions"]


def test_jit_plays_the_same_fight(data):
    assert leekwars.run_fight_json(data, duel_text(), jit=True) == golden_text()


def test_batch_in_threads(data):
    scenario = json.loads(duel_text())
    results = leekwars.run_fights_json(data, [scenario] * 8, threads=4)
    assert results == [golden_text()] * 8
    assert leekwars.run_fights(data, [duel_text()], threads=1) == [json.loads(golden_text())]


def test_replay_check(data):
    record = json.loads(golden_text())["record"]
    assert leekwars.replay_check(data, record) == {
        "ok": True,
        "actions": len(record["data"]["actions"]),
        "divergence": None,
    }
    record["data"]["actions"][5] = [7, 1]
    assert leekwars.replay_check(data, json.dumps(record))["ok"] is False


def test_errors(data):
    with pytest.raises(ValueError, match="teams"):
        leekwars.run_fight(data, {"teams": []})
    with pytest.raises(ValueError, match="scenario 1"):
        leekwars.run_fights(data, [duel_text(), {"type": "nope", "teams": [{}]}])
    with pytest.raises(ValueError):
        leekwars.GameData.from_json("{}")
    with pytest.raises(leekwars.LeekWarsError):
        leekwars.GameData.from_snapshot("/nonexistent")
    assert leekwars.version()


@pytest.mark.skipif(not VERDANT.is_dir(), reason="verdant not found")
def test_verdant_matches_the_rust_hash(data):
    files = {p.name: p.read_bytes().decode() for p in VERDANT.glob("*.ls")}
    # Same fingerprint as the Rust golden test: verdant evolves, so a golden recorded for
    # other files is skipped rather than failed.
    fp = hashlib.sha256()
    for name in sorted(files):
        fp.update(name.encode() + b"\0" + files[name].encode() + b"\0")
    recorded = (FIXTURES / "verdant.files.sha256").read_text().strip()
    if fp.hexdigest() != recorded:
        pytest.skip("verdant's files changed since the golden was recorded")
    scenario = json.loads((FIXTURES / "verdant.json").read_text())
    for team in scenario["teams"]:
        for entity in team["entities"]:
            entity["ai"]["files"] = files
    text = leekwars.run_fight_json(data, scenario)
    expected = (FIXTURES / "verdant.result.sha256").read_text().strip()
    assert hashlib.sha256(text.encode()).hexdigest() == expected
