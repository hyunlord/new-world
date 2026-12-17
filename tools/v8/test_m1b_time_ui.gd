# M1b localized stage boundaries, using the real inspector formatter and Locale.
# No bridge or simulation mutations; synthetic ages test presentation only.
extends SceneTree
const Inspector = preload("res://scripts/ui/panels/agent_inspector_panel.gd")

func _init() -> void:
	call_deferred("run")

func run() -> void:
	var failures: int = 0
	var cases: Array = [[1, 0, true, 9, "INFANT"], [1, 2, true, 9, "INFANT"], [1, 3, false, 9, "CHILD"], [1, 8, false, 9, "CHILD"], [1, 9, false, 9, "APPRENTICE"], [1, 15, false, 9, "APPRENTICE"], [0, 16, false, 9, "ADULT"], [0, 59, false, 9, "ADULT"], [2, 60, false, 9, "ELDER"], [1, 15, false, -1, "CHILD"], [1, 11, false, 12, "CHILD"], [1, 12, false, 12, "APPRENTICE"]]
	for row: Array in cases:
		if Inspector.age_stage_key(row[0], row[1], row[2], row[3]) != "INSPECTOR_STAGE_" + row[4]:
			failures += 1
	var locale: Node = root.get_node("Locale")
	for language: String in ["ko", "en"]:
		locale.call("set_language", language)
		if str(locale.call("ltr", "INSPECTOR_STAGE_APPRENTICE")) != ("견습생" if language == "ko" else "Apprentice"):
			failures += 1
		if str(locale.call("ltr", "INSPECTOR_AGE_FMT")) % 25 != ("25살" if language == "ko" else "Age 25"):
			failures += 1
	print("M1B_TIME_UI_DONE cases=16 failures=%d" % failures)
	quit(1 if failures else 0)
