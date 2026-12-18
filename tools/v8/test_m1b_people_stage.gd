# M1b model selection follows authoritative bridge stages, including apprentices.
# Bridge methods: none; synthetic snapshots exercise the real people renderer selector.
extends SceneTree
const People = preload("res://scripts/world3d/people3d.gd")

func _init() -> void:
	var snap: Dictionary = {
		"ages_years": PackedInt32Array([0, 9, 13, 15, 16, 17, 55, 59, 60, 76, 2]),
		"life_stages": PackedByteArray([1, 1, 1, 1, 0, 0, 0, 0, 2, 2, 255]),
		"sexes": PackedByteArray([0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1]),
	}
	var expected: Array[int] = [2, 2, 2, 2, 0, 1, 0, 1, 3, 3, 1]
	var failures: int = 0
	for i: int in expected.size():
		failures += _check(snap, i, expected[i], "age=%d stage=%d" % [snap["ages_years"][i], snap["life_stages"][i]])
	# Missing, short or mistyped stage columns use the ordinary adult fallback, never an age heuristic.
	for stages: Variant in [null, PackedByteArray(), [1]]:
		failures += _check({"ages_years": PackedInt32Array([3]), "life_stages": stages}, 0, 0, "absent stage")
	failures += _check({}, 0, 0, "empty snapshot")
	failures += _check({"life_stages": PackedByteArray([1, 2])}, 0, 2, "child without age")
	failures += _check({"life_stages": PackedByteArray([1, 2])}, 1, 3, "elder without age")
	print("M1B_PEOPLE_STAGE_DONE cases=17 failures=%d" % failures)
	quit(1 if failures else 0)

func _check(snap: Dictionary, index: int, expected: int, label: String) -> int:
	var actual: String = People.style2_model(snap, index)
	if actual == People.STYLE2_MODELS[expected]:
		return 0
	push_error("M1B_PEOPLE_STAGE %s: got %s expected %s" % [label, actual, People.STYLE2_MODELS[expected]])
	return 1
