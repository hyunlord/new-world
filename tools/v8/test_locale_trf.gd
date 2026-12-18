# tools/v8/test_locale_trf.gd — unit test of Locale.trf / Locale.format_text (M1 9.7).
# Purpose: placeholder substitution with {name} params on the real locale tables (ko default, then en),
#   including the M1.5 year key UI_TIME_YEAR_FMT as the top bar formats it (String.format), and the M3 quality
#   words (EconomyText.quality, band edges), and the M4 knowledge formats (KnowledgeText: era line, badge, warning,
#   wait line with 을/를, subject 이/가, discovery condition, gate, inspector entry, days ago, lesson, teach row, loss).
# Bridge methods called: bootstrap_catalog.
# usage: Godot --headless --path . --script res://tools/v8/test_locale_trf.gd
#   prints TRF_TEST_PASS and exits 0, or prints each failure and exits 1.
extends SceneTree

const LocaleScript = preload("res://scripts/core/locale.gd")
const EconomyTextScript = preload("res://scripts/ui/economy_text.gd")
const KnowledgeTextScript = preload("res://scripts/ui/knowledge_text.gd")
const ChronicleText = preload("res://scripts/ui/chronicle_text.gd")
const Content = preload("res://scripts/ui/content_context.gd")
const OrderTool = preload("res://scripts/world/colony/order_tool.gd")

var _failures: int = 0


func _init() -> void:
	call_deferred("_run")


func _check(label: String, got: String, want: String) -> void:
	if got != want:
		_failures += 1
		print("TRF_TEST_FAIL %s: got '%s' want '%s'" % [label, got, want])


func _run() -> void:
	var boot: Dictionary = WorldSimNode.bootstrap_catalog()
	var boot_ok: Variant = boot.get("ok", false)
	if not boot_ok is bool or boot_ok != true:
		print("TRF_TEST_FAIL content bootstrap: %s" % str(boot.get("error", "missing affirmative bootstrap receipt")))
		quit(1)
		return
	var registry_revision: String = str(boot.get("registry_revision", ""))
	if registry_revision.is_empty() or Content.revision() != registry_revision:
		print("TRF_TEST_FAIL content bootstrap: UI catalog revision missing or mismatched")
		quit(1)
		return
	_check("one", LocaleScript.format_text("{count}개", {"count": 12}), "12개")
	_check("two", LocaleScript.format_text("통나무 {delivered}/{needed}", {"delivered": 3, "needed": 12}), "통나무 3/12")
	_check("repeat", LocaleScript.format_text("{a}-{a}", {"a": "x"}), "x-x")
	_check("missing param stays", LocaleScript.format_text("{a} {b}", {"a": 1}), "1 {b}")
	_check("extra param ignored", LocaleScript.format_text("no slots", {"a": 1}), "no slots")
	_check("braces only on names", LocaleScript.format_text("{count", {"count": 5}), "{count")
	var locale: Node = root.get_node_or_null("Locale")
	if locale == null:
		_failures += 1
		print("TRF_TEST_FAIL no Locale autoload")
	else:
		locale.call("set_language", "ko")
		_check("m2 ko refusal", ChronicleText.refusal_sentence({"subject": 1, "value": 24975, "cause": 2}, locale, true).replace("\u2060", ""),
			ChronicleText.Names.present(1, "ko").replace("\u2060", "") + ": 지시를 공개 거부했습니다 (W 24.975 · 목격자 2명).")
		_test_automatic_zone_notice(locale, "이 구역은 마을이 세운 계획이어서 지울 수 없어요.", "구역 2칸 지움")
		var refusal_row: Dictionary = {"kind": 79, "subject": 1, "value": 24975, "cause": 2, "tick": 0}
		_check("m2 refusal feed", ChronicleText.line(refusal_row, -1, locale, {"ticks_per_day": 1440}, true),
			(ChronicleText.loc(locale, "CHRONICLE_DAY_FMT") % 1) + " · " + ChronicleText.refusal_sentence(refusal_row, locale))
		_test_food_evidence(locale)
		_check("ko table", str(locale.call("trf", "UI_BLUEPRINT_LOGS", {"delivered": 5, "needed": 12})), "통나무 5/12")
		_check("ko count", str(locale.call("trf", "UI_ORDER_RESULT_COUNT", {"count": 15})), "15개")
		_check("ko year", str(locale.call("ltr", "UI_TIME_YEAR_FMT")).format({"year": 1}), "1년 차")
		# M3 goal 3.4: quality words, band edges.
		_check("quality 62", EconomyTextScript.quality(locale, 62), "훌륭 (62)")
		_check("quality 59", EconomyTextScript.quality(locale, 59), "좋음 (59)")
		_check("quality 19", EconomyTextScript.quality(locale, 19), "조악 (19)")
		_check("quality 20", EconomyTextScript.quality(locale, 20), "보통 (20)")
		_check("quality 79", EconomyTextScript.quality(locale, 79), "훌륭 (79)")
		_check("quality 80", EconomyTextScript.quality(locale, 80), "걸작 (80)")
		_check("quality 100", EconomyTextScript.quality(locale, 100), "걸작 (100)")
		_check("quality 0", EconomyTextScript.quality(locale, 0), "조악 (0)")
		_check("stack fmt", EconomyTextScript.stack(locale, 4, "flint", 1, 45), "부싯돌 날 ×1 · 좋음 (45)")
		# M4 format keys (docs/v8/m4/M4_LOCALE.md), with the Korean particles chosen from the last syllable.
		_check("m4 era", KnowledgeTextScript.era_line(locale, {"era": 1, "progress": 318}), "신석기 전환기 31 %")
		_check("m4 era 0", KnowledgeTextScript.era_line(locale, {"era": 0, "progress": 0}), "구석기 0 %")
		_check("m4 badge", str(locale.call("trf", "M4_HUD_AT_RISK_FMT", {"count": 2})), "⚠ 기술 위험 2")
		_check("m4 warning", str(locale.call("trf", "M4_WARN_AT_RISK", {"node": KnowledgeTextScript.node_name(locale, 10), "name": "카토"})), "⚠ 문 만들기: 카토만 앎")
		_check("m4 wait vowel", KnowledgeTextScript.wait_line(locale, 19), "기다리는 중: 토기 굽기를 아는 사람이 없음")
		_check("m4 wait final", KnowledgeTextScript.wait_line(locale, 14), "기다리는 중: 채석을 아는 사람이 없음")
		_check("m4 wait paren", KnowledgeTextScript.wait_line(locale, 3), "기다리는 중: 돌 깨기(타제)를 아는 사람이 없음")
		_check("m4 subject", KnowledgeTextScript.with_subject(locale, "돌도끼"), "돌도끼가")
		_check("m4 subject final", KnowledgeTextScript.with_subject(locale, "간석기 돌"), "간석기 돌이")
		_check("m4 cond knows", KnowledgeTextScript.condition(locale, {"cond_kinds": PackedInt64Array([2]), "cond_names": PackedStringArray(["hafting"]),
			"cond_amounts": PackedInt64Array([500])}, 0), "자루 달기를 50 % 이상 아는 사람")
		_check("m4 cond stock", KnowledgeTextScript.condition(locale, {"cond_kinds": PackedInt64Array([0]), "cond_names": PackedStringArray(["raw_pot"]),
			"cond_amounts": PackedInt64Array([2])}, 0), "빚은 토기 2개 이상 쌓아 둠")
		_check("m4 gate", KnowledgeTextScript.gate(locale, {"gate_kinds": PackedInt64Array([0]), "gate_names": PackedStringArray(["fire_pot"])}, 0), "제작: 토기 굽기")
		_check("m4 entry", str(locale.call("trf", "M4_INSPECT_ENTRY_FMT", {"node": "문 만들기", "state": KnowledgeTextScript.entry_state(locale, 1),
			"source": KnowledgeTextScript.source(locale, 2)})), "문 만들기 · 배우는 중 (구전)")
		_check("m4 days", KnowledgeTextScript.days_ago(locale, 3), "3일 전")
		_check("m4 lesson", str(locale.call("trf", "M4_LESSON_LEARNING_FMT", {"partner": "카토", "node": "문 만들기"})), "배우는 중: 카토에게서 문 만들기")
		_check("m4 teach row", str(locale.call("trf", "M4_TEACH_ROW_FMT", {"teacher": "카토", "learner": "미나", "node": "문 만들기"})), "카토 → 미나 · 문 만들기")
		_check("m4 lost", str(locale.call("trf", "CHRONICLE_KNOWLEDGE_LOST_FMT", {"node": "문 만들기", "person": "카토"})), "기술 소실: 문 만들기 (마지막: 카토)")
		_check_food_chronicle(locale, 27, "구운 뿌리를")
		_check_food_chronicle(locale, 23, "죽을")
		locale.call("set_language", "en")
		_check("m2 en refusal", ChronicleText.refusal_sentence({"subject": 1, "value": 24975, "cause": 2}, locale, true).replace("\u2060", ""),
			ChronicleText.Names.present(1, "en").replace("\u2060", "") + " publicly refused an order (W 24.975; 2 witnesses).")
		_test_automatic_zone_notice(locale, "This zone is the village's own plan and stays in place.", "2 zone tiles removed")
		_test_food_evidence(locale)
		_check_food_chronicle(locale, 27, EconomyTextScript.item(locale, 27))
		_check("m4 en era", KnowledgeTextScript.era_line(locale, {"era": 1, "progress": 318}), "Neolithic transition 31 %")
		_check("m4 en wait", KnowledgeTextScript.wait_line(locale, 19), "Waiting: nobody knows Pot firing")
		_check("m4 en warning", str(locale.call("trf", "M4_WARN_AT_RISK", {"node": "Doorways", "name": "Kato"})), "⚠ Doorways: only Kato knows")
		_check("en table", str(locale.call("trf", "UI_BLUEPRINT_LOGS", {"delivered": 5, "needed": 12})), "5/12 logs")
		_check("en year", str(locale.call("ltr", "UI_TIME_YEAR_FMT")).format({"year": 3}), "Year 3")
		_check("missing key", str(locale.call("trf", "NO_SUCH_KEY_M1", {"a": 1})), "NO_SUCH_KEY_M1")
		locale.call("set_language", "ko")
	if _failures == 0:
		print("TRF_TEST_PASS")
		quit(0)
	else:
		quit(1)


func _test_automatic_zone_notice(locale: Node, notice: String, removed: String) -> void:
	var result: Dictionary = {"accepted": false, "reason": "nothing", "automatic_zone_preserved": true}
	_check("automatic zone retained", OrderTool.toast_text(result, locale, "cmd_remove_zone_area"), notice)
	result["accepted"] = true
	result["count"] = 2
	_check("mixed zone removal", OrderTool.toast_text(result, locale, "cmd_remove_zone_area"), removed + " · " + notice)
	result["automatic_zone_preserved"] = false
	_check("manual zone removal", OrderTool.toast_text(result, locale, "cmd_remove_zone_area"), removed)
	var overlay: Dictionary = {"layout_zones": [{"xs": PackedInt64Array([4, 5]), "ys": PackedInt64Array([6, 6])}]}
	_check("reverse rectangle overlap", str(OrderTool.automatic_zone_overlaps(overlay, Vector2i(8, 9), Vector2i(5, 6))), "true")
	_check("outside rectangle", str(OrderTool.automatic_zone_overlaps(overlay, Vector2i(4, 4), Vector2i(8, 5))), "false")
	_check("manual-only overlay", str(OrderTool.automatic_zone_overlaps({}, Vector2i.ZERO, Vector2i(100, 100))), "false")


func _check_food_chronicle(locale: Node, item_code: int, expected_item: String) -> void:
	var row: Dictionary = {"kind": 48, "subject": 1, "cause": item_code, "tick": 0}
	var sentence: String = ChronicleText.sentence(row, -1, locale, {})
	var expected: String = str(locale.call("ltr", "M6A_CHRON_COOKED")).format({"person": ChronicleText.person(1, locale), "item": expected_item})
	_check("cooked meal particle %s %d" % [ChronicleText.language(locale), item_code], sentence.replace("\u2060", ""), expected.replace("\u2060", ""))
	var line: String = ChronicleText.line(row, -1, locale, {"ticks_per_day": 1440}, true)
	_check("cooked meal names eater once %s" % ChronicleText.language(locale), str(line.count("[url=person:1]")), "1")
	_check("cooked meal why sentence names eater once", str(sentence.count("[url=person:1]")), "1")


func _test_food_evidence(locale: Node) -> void:
	var receipt: Dictionary = {"schema_version": 1, "type": "acquisition", "receipt": {"tick": 90, "reason": "work_disabled"}, "flow": {"scope": "colony", "from_tick": 80, "to_tick": 100, "harvested_units": 2, "craft_input_units": 3, "craft_output_units": 4, "eaten_units": 5, "spoiled_units": 6, "lost_units": 7, "imported_units": 8, "exported_units": 9}}
	var rows: Array[Dictionary] = ChronicleText.rows({"tick": PackedInt64Array([100, 101]), "food_evidence": [receipt, {}]})
	_check("food evidence dictionary retained", str(rows[0].get("food_evidence", {}) == receipt), "true")
	_check("legacy evidence remains absent", str(rows[1].get("food_evidence", {}).is_empty()), "true")
	var sentence: String = ChronicleText.sentence({"kind": 53, "food_evidence": receipt}, -1, locale, {}).replace("\u2060", "")
	_check("food evidence reason localized", str(sentence.contains(str(locale.call("ltr", "M6A_REASON_WORK_DISABLED")))), "true")
	_check("food evidence colony scope explicit", str(sentence.contains(str(locale.call("ltr", "M6A_SCOPE_COLONY")))), "true")
	_check("food evidence no raw placeholders", str(sentence.contains("{") or sentence.contains("M6A_")), "false")
	_check("missing operation honest", ChronicleText.sentence({"kind": 53}, -1, locale, {}).replace("\u2060", ""), str(locale.call("ltr", "M6A_EVIDENCE_MISSING")))

	var config: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://assets/ui/food_chronicle.json"))
	for reason: String in config.get("reasons", {}):
		receipt["receipt"]["reason"] = reason
		if reason == "cancelled": receipt["receipt"]["cancel_reason"] = "command"
		var rendered: String = ChronicleText.sentence({"kind": 53, "food_evidence": receipt}, -1, locale, {}).replace("\u2060", "")
		_check("typed acquisition reason " + reason, str(rendered.contains(str(locale.call("ltr", config["reasons"][reason])))), "true")
	for operation: String in ["intake", "stored"]:
		var detail: Dictionary = {"schema_version": 1, "type": operation, "owner": {"kind": "pot"}, "item": 0, "born_day": 2, "lifetime_days": 8, "pieces": 3}
		var rendered: String = ChronicleText.sentence({"kind": 53, "food_evidence": detail}, -1, locale, {})
		_check("operation rendered " + operation, str(not rendered.is_empty() and not rendered.contains("{") and not rendered.contains("M6A_")), "true")
