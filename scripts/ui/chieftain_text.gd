# Presentation of authoritative chieftain decisions. No bridge calls or simulation policy.
extends RefCounted

const BANDS: Dictionary = {"accept": "M2_BAND_ACCEPT", "delay": "M2_BAND_DELAY", "petition": "M2_BAND_PETITION", "refuse": "M2_BAND_REFUSE"}
const TERMS: Dictionary = {"legitimacy": "M2_TERM_LEGITIMACY", "duty": "M2_TERM_DUTY", "trust": "M2_TERM_TRUST", "reward": "M2_TERM_REWARD", "fit": "M2_TERM_FIT", "risk": "M2_TERM_RISK", "fear": "M2_TERM_FEAR", "fatigue": "M2_TERM_FATIGUE", "discontent": "M2_TERM_DISCONTENT", "value_conflict": "M2_TERM_VALUE_CONFLICT"}
const FAMILIES: Dictionary = {"build": "M2_BUILD", "food_stock": "M2_FOOD", "work_zone": "M2_ZONE"}
const HOLDS: Dictionary = {"rest_first": "M2_REST_PENDING", "food": "M2_HOLD_FOOD", "water": "M2_HOLD_WATER", "sleep": "M2_HOLD_SLEEP", "commitment": "M2_HOLD_COMMITMENT", "combat": "M2_HOLD_COMBAT", "breakdown": "M2_HOLD_BREAKDOWN"}
const ICONS: Dictionary = {"accept": "●", "delay": "◷", "petition": "?", "refuse": "×"}

static func loc(locale: Node, key: String) -> String:
	return str(locale.call("ltr", key)) if locale != null else key

static func score(value: int) -> String:
	return str(roundi(float(value) / 1000.0))

static func family(locale: Node, value: String) -> String:
	return loc(locale, str(FAMILIES.get(value, "UI_UNKNOWN")))

static func band(locale: Node, value: String) -> String:
	return "%s %s" % [ICONS.get(value, "?"), loc(locale, str(BANDS.get(value, "UI_UNKNOWN")))]

static func decision(locale: Node, row: Dictionary, details: bool = true, tick: int = 0) -> String:
	var text: String = "%s · W %s" % [band(locale, str(row.get("band", ""))), score(int(row.get("score_milli", 0)))]
	if int(row.get("reassigned_to", -1)) >= 0:
		return loc(locale, "M2_REASSIGNED").format(row) + "\n" + loc(locale, "M2_LAST_DECISION") + ": " + text
	var hold: String = str(row.get("hold_reason", ""))
	if hold.is_empty() and bool(row.get("rest_pending", false)):
		hold = "rest_first"
	if not hold.is_empty():
		var reason: String = loc(locale, str(HOLDS.get(hold, "M2_HOLD_OTHER")))
		text = loc(locale, "M2_ON_HOLD").format({"reason": reason}) + "\n" + loc(locale, "M2_LAST_DECISION") + ": " + text
	elif not bool(row.get("active", false)):
		text += " · " + loc(locale, "M2_LAST_DECISION")
	if hold.is_empty() and str(row.get("band", "")) == "delay":
		text += " · " + loc(locale, "M2_DELAY_LEFT").format({"ticks": maxi(0, int(row.get("ready_at", 0)) - tick)})
	if details:
		for raw: Variant in row.get("terms", []):
			if raw is Dictionary:
				var value: int = int(raw.get("value_milli", 0))
				text += "\n%s %s%s" % [loc(locale, str(TERMS.get(str(raw.get("term", "")), "UI_UNKNOWN"))), "+" if value >= 0 else "", score(value)]
		var risk_present: bool = false
		for term: Variant in row.get("terms", []):
			if term is Dictionary and str(term.get("term", "")) == "risk" and int(term.get("value_milli", 0)) < 0:
				risk_present = true
		if risk_present:
			text += "\n" + loc(locale, "M2_ESCORT_NOTE")
		for raw: Variant in row.get("remedies", []):
			if raw is Dictionary:
				var key: String = str({"extra_ration": "M2_REMEDY_RATION", "rest_first": "M2_REMEDY_REST", "escorts": "M2_REMEDY_ESCORTS", "pick_someone_else": "M2_REMEDY_REASSIGN"}.get(str(raw.get("kind", "")), "M2_REMEDY_REST"))
				text += "\n%s: +%s → W %s · %s" % [loc(locale, key).format(raw), score(int(raw.get("delta_milli", 0))), score(int(raw.get("score_milli", 0))), band(locale, str(raw.get("band", "")))]
				if str(raw.get("kind", "")) == "extra_ration" and not bool(raw.get("available", false)):
					text += "\n" + loc(locale, "M2_RATION_LOCAL_NOTE")
		if not row.get("remedies", []).is_empty():
			text += "\n" + loc(locale, "M2_REMEDY_FORECAST_NOTE")
	return text

static func returning(locale: Node, row: Dictionary) -> String:
	var text: String = loc(locale, "M2_RETURN_HOME").format(row)
	var hold: String = str(row.get("hold_reason", ""))
	if not hold.is_empty():
		text += "\n" + loc(locale, "M2_ON_HOLD").format({"reason": loc(locale, str(HOLDS.get(hold, "M2_HOLD_OTHER")))})
	return text

static func return_for(snapshot: Dictionary, agent_id: int) -> Dictionary:
	for row: Variant in snapshot.get("returns", []):
		if row is Dictionary and int(row.get("agent_id", -1)) == agent_id:
			return row
	return {}

static func waiting(locale: Node, row: Dictionary) -> String:
	var reason: String = loc(locale, str(HOLDS.get(str(row.get("hold_reason", "")), "M2_HOLD_OTHER")))
	return loc(locale, "M2_WAITING_ASSIGNMENT") + " · " + loc(locale, "M2_ON_HOLD").format({"reason": reason})

static func hold_for(snapshot: Dictionary, agent_id: int) -> Dictionary:
	for row: Variant in snapshot.get("resident_holds", []):
		if row is Dictionary and int(row.get("agent_id", -1)) == agent_id:
			return row
	return {}

static func impossible(locale: Node, row: Dictionary) -> String:
	var keys: Dictionary = {"path": "M2_BLOCK_PATH", "knowledge": "M2_BLOCK_KNOWLEDGE"}
	return loc(locale, "M2_IMPOSSIBLE").format({"reason": loc(locale, str(keys.get(str(row.get("reason", "")), "UI_UNKNOWN")))})

static func prefilters_for(locale: Node, snapshot: Dictionary, agent_id: int) -> String:
	var lines := PackedStringArray()
	for order: Variant in snapshot.get("orders", []):
		if order is not Dictionary:
			continue
		for row: Variant in order.get("prefilters", []):
			if row is Dictionary and int(row.get("agent_id", -1)) == agent_id:
				lines.append("%s #%s · %s" % [family(locale, str(order.get("family", ""))), order.get("id", 0), impossible(locale, row)])
	return "\n".join(lines)

static func person_reason(locale: Node, snapshot: Dictionary, agent_id: int) -> String:
	var trip: Dictionary = return_for(snapshot, agent_id)
	if not trip.is_empty():
		return returning(locale, trip)
	var waiting_row: Dictionary = hold_for(snapshot, agent_id)
	if not waiting_row.is_empty():
		return waiting(locale, waiting_row)
	var blocked: String = prefilters_for(locale, snapshot, agent_id)
	if not blocked.is_empty():
		return blocked
	var selected: Dictionary = {}
	var selected_order: int = -1
	for order: Variant in snapshot.get("orders", []):
		if order is not Dictionary:
			continue
		for row: Variant in order.get("decisions", []):
			if row is not Dictionary or int(row.get("agent_id", -1)) != agent_id:
				continue
			var active: bool = bool(row.get("active", false))
			var was_active: bool = bool(selected.get("active", false))
			var order_id: int = int(order.get("id", 0))
			if selected.is_empty() or (active and not was_active) or (active == was_active and order_id > selected_order):
				selected = row
				selected_order = order_id
	if selected.is_empty():
		return ""
	if int(selected.get("reassigned_to", -1)) >= 0:
		return loc(locale, "M2_REASSIGNED").format(selected)
	var hold: String = str(selected.get("hold_reason", ""))
	if hold.is_empty() and bool(selected.get("rest_pending", false)):
		hold = "rest_first"
	if not hold.is_empty():
		return loc(locale, "M2_ON_HOLD").format({"reason": loc(locale, str(HOLDS.get(hold, "M2_HOLD_OTHER")))})
	var summary: String = band(locale, str(selected.get("band", "")))
	if not bool(selected.get("active", false)):
		summary = loc(locale, "M2_LAST_DECISION") + ": " + summary
	var negative: Dictionary = {}
	for term: Variant in selected.get("terms", []):
		if term is Dictionary and int(term.get("value_milli", 0)) < int(negative.get("value_milli", 0)):
			negative = term
	if not negative.is_empty():
		summary += " — %s %s" % [loc(locale, str(TERMS.get(str(negative.get("term", "")), "UI_UNKNOWN"))), score(int(negative.get("value_milli", 0)))]
	return summary

static func person(locale: Node, snapshot: Dictionary, agent_id: int) -> String:
	var lines := PackedStringArray()
	var trip: Dictionary = return_for(snapshot, agent_id)
	if not trip.is_empty():
		lines.append(returning(locale, trip))
	var waiting_row: Dictionary = hold_for(snapshot, agent_id)
	if not waiting_row.is_empty():
		lines.append(waiting(locale, waiting_row))
	var blocked: String = prefilters_for(locale, snapshot, agent_id)
	if not blocked.is_empty():
		lines.append(blocked)
	for raw: Variant in snapshot.get("orders", []):
		if raw is not Dictionary:
			continue
		for row: Variant in raw.get("decisions", []):
			if row is Dictionary and int(row.get("agent_id", -1)) == agent_id:
				lines.append("%s #%s\n%s" % [family(locale, str(raw.get("family", ""))), raw.get("id", 0), decision(locale, row, true, int(snapshot.get("tick", 0)))])
	return "\n\n".join(lines)

static func order_status(locale: Node, row: Dictionary) -> String:
	var keys: Dictionary = {"building": "M2_STATUS_BUILDING", "complete": "M2_STATUS_COMPLETE", "cancelled": "M2_STATUS_CANCELLED", "unavailable": "M2_STATUS_UNAVAILABLE", "active": "M2_STATUS_ACTIVE"}
	return loc(locale, str(keys.get(str(row.get("status", "")), "UI_UNKNOWN")))

static func parameters(locale: Node, row: Dictionary) -> String:
	match str(row.get("family", "")):
		"build":
			return loc(locale, "M2_BUILD_PARAMETERS").format(row)
		"food_stock":
			return loc(locale, "M2_FOOD_PARAMETERS").format(row)
		"work_zone":
			return loc(locale, "M2_ZONE_PARAMETERS").format(row)
	return ""
