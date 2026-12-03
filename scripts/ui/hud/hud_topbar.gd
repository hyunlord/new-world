# hud_topbar.gd (UI/HudTopbar in scenes/main.tscn): top bar with the date (M1.5 calendar: "3년 차 · 봄 2일째"),
#   clock (dawn/day/evening/night), population, villages, shelters (V7 shelters +
#   M1 huts and intact roofed templates), construction sites and blueprints, stored food and firewood, logs lying in
#   stacks (M1 items), wild berries on the whole map, births, deaths, cold count, pause and display speed;
#   L toggles ko/en.
# M4 (goal 9.1): beside the calendar the era line "신석기 전환기 31 %" (get_tech `era`, `progress` ‰ as whole percent)
#   and the badge button "⚠ 기술 위험 N" (`at_risk`; red when N ≥ 1) that opens the tech map (UI/TechPanel); on the
#   lower row, while N ≥ 1, the warning "⚠ 문 만들기: 카토만 앎" naming the first at-risk node and its one holder
#   (`first_names`). This node creates the tech map (UI/TechPanel, tech_panel.gd) and the teach dialog
#   (UI/TeachPanel, teach_panel.gd) beside itself.
# M5 (goal 3.5): this node also creates the story banner (UI/StoryBanner, story_banner.gd: pressure and wolf banners,
#   the wolves' pulse, the mood legend and the drafted list) beside itself.
# M5.5 (goal §9): it also creates the neighbours panel (UI/NeighboursPanel, N), the migrant dialog (UI/MigrantPanel)
#   and the trade dialog (UI/TradePanel) beside itself, after the story banner so the dialogs draw over it.
# Read-only, localized counters from authoritative simulation snapshots.
# Bridge methods: via SimReads get_agent_snapshot, get_settlement_snapshot, get_construction_snapshot,
#   get_building_snapshot, get_ui_facts, get_time_snapshot (day_index, time_of_day, season, day_of_season, days_per_season,
#   winter_severity, year_index), get_resource_snapshot, get_tallies, get_colony_overlay, get_tech, get_story.
extends Control

const Content = preload("res://scripts/ui/content_context.gd")
const ControlsCatalog = preload("res://scripts/ui/mux/controls_catalog.gd")
const ArtUI = preload("res://scripts/ui/panels/art_ui.gd")
const Icons = preload("res://scripts/ui/hud/ui1_icons.gd")
const KnowledgeText = preload("res://scripts/ui/knowledge_text.gd")
const Names = preload("res://scripts/ui/person_names.gd")
const TechPanel = preload("res://scripts/ui/panels/tech_panel.gd")
const TeachPanel = preload("res://scripts/ui/panels/teach_panel.gd")
const StoryBanner = preload("res://scripts/ui/hud/story_banner.gd")
const NeighboursPanel = preload("res://scripts/ui/panels/neighbours_panel.gd")
const MigrantPanel = preload("res://scripts/ui/panels/migrant_panel.gd")
const PolicyPanel = preload("res://scripts/ui/panels/policy_panel.gd")
const TradePanel = preload("res://scripts/ui/panels/trade_panel.gd")
const RISK_COLOR: Color = Color("e05a48")
const QUIET_COLOR: Color = Color("c8b89a")

const FOOD_REFRESH_SECONDS: float = 0.5
const COUNTER_REFRESH_SECONDS: float = 0.15
## PERF2-1 D: the tick the counters and the food supply were last read at; a poll without a new tick does nothing.
var _counter_tick: int = -1
var _food_tick: int = -1
## The cold label's highlight and the risk badge colour last applied (theme overrides only on change).
var _cold_highlight: int = -1
var _risk_colour: Color = Color(-1, -1, -1, -1)
var _controls: ControlsCatalog = ControlsCatalog.new()
var _world_sim: Node = null
var _shelters_label: Button
var _agents_label: Button
var _settlements_label: Label
var _settlements_row: HBoxContainer
var _sites_label: Button
var _locale: Node = null
var _clock_label: Button
var _resource_labels: Array[Label] = []
var _cold_label: Label
var _cold_icon: TextureRect
var _winter_label: Label
var _wood_label: Label
var _wood_row: HBoxContainer
var _logs_label: Label
var _speed_label: Label
var _zoom_label: Label
var _display_speed: float = 1.0
var _camera: Camera2D
var _controls_paused: bool = false
var _controls_zoom: float = -1.0
var _pause_icon: Control
var _death_total: int = 0
## M4: the era line, the at-risk badge (opens the tech map) and the at-risk warning line.
var _era_label: Label
var _next_era_label: Label  # FRAME1 F4: progress toward the next era
var _risk_button: Button
var _warn_label: Label
## M-LOOP §1.2b: compact upper-row labels replacing the lower row.
var _food_compact: Button
var _wood_compact: Button
var _speed_compact: Button
var _food_tooltip: PanelContainer
var _food_tooltip_text: Label
var _food_supply: Dictionary = {}
var _food_poll_left: float = 0.0
var _counter_poll_left: float = 0.0
var _legacy_food: int = 0
var _lower_row: HBoxContainer
const DEATH_TALLY_KEYS: Array[String] = ["deaths_starvation", "deaths_dehydration", "deaths_combat", "deaths_old_age", "deaths_exposure"]


func _ready() -> void:
	_world_sim = get_node_or_null("/root/Main/WorldSim")
	_camera = get_node_or_null("/root/Main/Camera2D") as Camera2D

	_locale = get_node_or_null("/root/Locale")
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var panel: PanelContainer = ArtUI.panel(self, Rect2(12, 12, 0, 0))
	panel.add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	var column: VBoxContainer = VBoxContainer.new()
	column.add_theme_constant_override("separation", 0)
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(column)
	var hbox: HBoxContainer = HBoxContainer.new()
	hbox.add_theme_constant_override("separation", 8)
	hbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(hbox)
	_clock_label = _chip(hbox, "DateChip", "calendar")
	_agents_label = _chip(hbox, "PopulationChip", "people")
	_shelters_label = _chip(hbox, "ShelterChip", "house")
	_sites_label = _chip(hbox, "ConstructionChip", "build")
	_food_compact = _chip(hbox, "FoodChip", "food")
	_food_compact.focus_mode = Control.FOCUS_ALL
	_food_compact.mouse_entered.connect(_show_food_tooltip)
	_food_compact.mouse_exited.connect(_hide_food_tooltip)
	_food_compact.focus_entered.connect(_show_food_tooltip)
	_food_compact.focus_exited.connect(_hide_food_tooltip)
	_food_compact.pressed.connect(_show_food_tooltip)
	_wood_compact = _chip(hbox, "FirewoodChip", "wood")
	_speed_compact = _chip(hbox, "SpeedChip", "speed")
	_settlements_row = HBoxContainer.new()
	_settlements_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hbox.add_child(_settlements_row)
	_settlements_label = ArtUI.pair(_settlements_row, "settlements")
	_winter_label = Label.new()
	_winter_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hbox.add_child(_winter_label)
	_food_tooltip = ArtUI.panel(self, Rect2())
	_food_tooltip.name = "FoodTooltip"
	_food_tooltip.z_index = 1
	_food_tooltip_text = Label.new()
	_food_tooltip_text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_food_tooltip.add_child(_food_tooltip_text)
	_food_tooltip.hide()
	var lower: HBoxContainer = HBoxContainer.new()
	lower.add_theme_constant_override("separation", 8)
	lower.visible = false
	_era_label = Label.new()
	_era_label.name = "EraLabel"
	lower.add_child(_era_label)
	_next_era_label = Label.new()
	_next_era_label.name = "NextEraLabel"
	lower.add_child(_next_era_label)
	_risk_button = Button.new()
	_risk_button.name = "RiskBadge"
	_risk_button.pressed.connect(open_tech_map)
	lower.add_child(_risk_button)
	_lower_row = lower
	column.add_child(lower)
	for role: String in ["food", "foraged_food", "births", "deaths"]:
		_resource_labels.append(ArtUI.pair(lower, role))
		if role == "food":
			_wood_row = HBoxContainer.new()
			_wood_row.mouse_filter = Control.MOUSE_FILTER_IGNORE
			_wood_row.add_theme_constant_override("separation", 8)
			lower.add_child(_wood_row)
			_wood_label = Label.new()
			_wood_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
			_wood_row.add_child(_wood_label)
			_wood_row.hide()
			var logs_gap: Control = Control.new()
			logs_gap.custom_minimum_size.x = 8
			logs_gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
			lower.add_child(logs_gap)
			_logs_label = Label.new()
			_logs_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
			lower.add_child(_logs_label)
			_logs_label.hide()
			var cold_gap: Control = Control.new()
			cold_gap.custom_minimum_size.x = 8
			cold_gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
			lower.add_child(cold_gap)
			_cold_label = Label.new()
			_cold_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
			lower.add_child(_cold_label)
			_cold_label.hide()
			_cold_icon = _make_cold_icon()
			lower.add_child(_cold_icon)
			_cold_icon.hide()
			var warn_gap: Control = Control.new()
			warn_gap.custom_minimum_size.x = 16
			warn_gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
			lower.add_child(warn_gap)
			_warn_label = Label.new()
			_warn_label.name = "RiskWarning"
			_warn_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
			_warn_label.add_theme_color_override("font_color", RISK_COLOR)
			lower.add_child(_warn_label)
			_warn_label.hide()
	var spacer: Control = Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lower.add_child(spacer)
	_zoom_label = Label.new()
	_zoom_label.name = "Zoom"
	_zoom_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	lower.add_child(_zoom_label)
	_zoom_label.hide() # Kept for existing zoom_text() consumers; MapControls owns the visible level.
	_pause_icon = ArtUI.icon("pause")
	lower.add_child(_pause_icon)
	_speed_label = ArtUI.pair(lower, "speed")


	for entry: Array in [["TechPanel", TechPanel], ["TeachPanel", TeachPanel], ["StoryBanner", StoryBanner], ["NeighboursPanel", NeighboursPanel],
			["MigrantPanel", MigrantPanel], ["TradePanel", TradePanel], ["PolicyPanel", PolicyPanel]]:
		if get_parent() != null and get_parent().get_node_or_null(str(entry[0])) == null:
			var panel_node: Control = (entry[1] as GDScript).new()
			panel_node.name = str(entry[0])
			get_parent().add_child.call_deferred(panel_node)

	# Missing WorldSim is tolerated silently — counters stay at their
	# default values. No push_error / push_warning here so the edge-case
	# (HUD instantiated before SimBridge registers) does not spam logs.

	_poll_food_supply()
	_refresh()
	_refresh_controls(true)
	_refresh_tooltips()
	if _locale != null:
		_locale.connect("language_changed", _on_language_changed)


func _chip(row: HBoxContainer, node_name: String, role: String) -> Button:
	var chip: Button = Button.new()
	chip.name = node_name
	chip.theme_type_variation = &"UI1Chip"
	chip.focus_mode = Control.FOCUS_NONE
	chip.icon = Icons.texture(role)
	row.add_child(chip)
	return chip


func _on_language_changed(_language: String) -> void:
	_refresh_tooltips()
	_refresh()
	_refresh_controls(true)
	if _food_tooltip.visible:
		_place_food_tooltip()


func _poll_food_supply() -> void:
	_food_supply = _snapshot("get_ui_facts").get("food_chain", {})


func _show_food_tooltip() -> void:
	_food_tooltip.show()
	_place_food_tooltip()


func _hide_food_tooltip() -> void:
	if not _food_compact.has_focus() and not _food_compact.get_global_rect().has_point(get_global_mouse_position()):
		_food_tooltip.hide()


func _place_food_tooltip() -> void:
	var lines: PackedStringArray = [_loc("UI1_FOOD_STOCK").format({"stock": _food_stock()})]
	if bool(_food_supply.get("found", false)) and _food_supply.has("daily_milli"):
		var daily: float = _safe_float(_food_supply["daily_milli"]) / 1000.0
		lines.append(_loc("UI1_FOOD_USE").format({"daily": "%.1f" % daily}))
	_food_tooltip_text.text = "\n".join(lines)
	var chip_rect: Rect2 = _food_compact.get_global_rect()
	var minimum: Vector2 = _food_tooltip.get_combined_minimum_size()
	_food_tooltip.size = minimum
	_food_tooltip.global_position = Vector2(maxf(12.0, chip_rect.end.x - minimum.x), chip_rect.end.y + 8.0)


func _food_stock() -> int:
	return int(_food_supply.get("stored_units", _legacy_food)) if bool(_food_supply.get("found", false)) else _legacy_food


static func _safe_float(value: Variant) -> float:
	if value is float or value is int:
		var number: float = float(value)
		if is_finite(number):
			return number
	return 0.0


func _refresh_tooltips() -> void:
	for entry: Array in [[_clock_label, "MUX_TIP_CALENDAR", "language"], [_agents_label, "MUX_TIP_POPULATION", "select"],
			[_settlements_label, "MUX_TIP_SETTLEMENTS", "home"], [_shelters_label, "MUX_TIP_SHELTERS", "build"],
			[_sites_label, "MUX_TIP_SITES", "build"], [_winter_label, "MUX_TIP_WINTER", ""],
			[_wood_label, "MUX_TIP_FIREWOOD", "stockpile"], [_wood_compact, "MUX_TIP_FIREWOOD", "stockpile"], [_logs_label, "MUX_TIP_LOGS", "chop"],
			[_cold_label, "MUX_TIP_COLD", "select"], [_cold_icon, "MUX_TIP_COLD", "select"],
			[_era_label, "MUX_TIP_ERA", "tech"], [_risk_button, "MUX_TIP_TECH_RISK", "tech"],
			[_warn_label, "MUX_TIP_TECH_RISK", "teach"]]:
		_set_tip(entry[0], _loc(str(entry[1])) + ("\n" + _controls.tooltip(str(entry[2])) if str(entry[2]) != "" else ""))
	var keys: Array[String] = ["MUX_TIP_FOOD", "MUX_TIP_BERRIES", "MUX_TIP_BIRTHS", "MUX_TIP_DEATHS"]
	for i: int in _resource_labels.size():
		_set_tip(_resource_labels[i], _loc(keys[i]) + "\n" + _controls.tooltip("stockpile" if i < 2 else "chronicle"))
	_set_tip(_pause_icon, _controls.tooltip("pause"))
	var speeds: PackedStringArray = PackedStringArray()
	for i: int in range(1, 5): speeds.append(_controls.tooltip("speed_%d" % i))
	_set_tip(_speed_label, "\n".join(speeds))
	_set_tip(_speed_compact, _controls.tooltip("pause") + "\n" + "\n".join(speeds))


func _set_tip(control: Control, text: String) -> void:
	control.tooltip_text = text
	control.mouse_filter = Control.MOUSE_FILTER_STOP
	if control is Label and control.get_index() > 0:
		var icon: Control = control.get_parent().get_child(control.get_index() - 1) as Control
		if icon != null and icon.custom_minimum_size == Vector2(32, 32):
			icon.tooltip_text = text
			icon.mouse_filter = Control.MOUSE_FILTER_STOP


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_L:
		if _locale != null:
			var current: String = str(_locale.get("_current_lang"))
			_locale.call("set_language", "en" if current == "ko" else "ko")
			_refresh()
		get_viewport().set_input_as_handled()


func _process(delta: float) -> void:
	if _world_sim == null:
		return
	_refresh_controls()
	var reader: Node = SimReads.resolve(_world_sim)
	# Snapshots change only with a tick or a command (SimReads.invalidations): key every poll on both.
	var tick: int = int(_snapshot("get_time_snapshot").get("tick", -1)) * 4096 + (int(reader.get("invalidations")) % 4096 if reader != null else 0)
	_food_poll_left -= delta
	if _food_poll_left <= 0.0 and tick != _food_tick:
		_food_poll_left = FOOD_REFRESH_SECONDS
		_food_tick = tick
		_poll_food_supply()
	_counter_poll_left -= delta
	if _counter_poll_left > 0.0 or tick == _counter_tick:
		return
	_counter_poll_left = COUNTER_REFRESH_SECONDS
	_counter_tick = tick
	_refresh()
	if _food_tooltip.visible:
		_place_food_tooltip()


func _refresh() -> void:
	var agent_n: int = 0
	var settle_n: int = 0
	var site_n: int = 0
	var shelter_n: int = 0

	if _world_sim != null:
		var agent_snap: Variant = SimReads.read(_world_sim, "get_agent_snapshot")
		if agent_snap is Dictionary:
			var agent_dict: Dictionary = agent_snap
			var ids: Variant = agent_dict.get("ids", null)
			if ids is PackedInt64Array:
				var ids_arr: PackedInt64Array = ids
				agent_n = ids_arr.size()

		var settle_snap: Variant = SimReads.read(_world_sim, "get_settlement_snapshot")
		if settle_snap is Dictionary:
			var settle_dict: Dictionary = settle_snap
			var sids: Variant = settle_dict.get("ids", null)
			if sids is PackedInt64Array:
				var sids_arr: PackedInt64Array = sids
				settle_n = sids_arr.size()

		var construct_snap: Variant = SimReads.read(_world_sim, "get_construction_snapshot")
		if construct_snap is Dictionary:
			var construct_dict: Dictionary = construct_snap
			var cids: Variant = construct_dict.get("ids", null)
			if cids is PackedInt64Array:
				var cids_arr: PackedInt64Array = cids
				site_n = cids_arr.size()
		# M1 hut blueprints are ConstructionSite entities without a separate Position component, so the V7
		# construction snapshot (which joins ConstructionSite with Position) never lists them; count them here.
		var blueprint_xs: Variant = _snapshot("get_colony_overlay").get("site_xs", null)
		if blueprint_xs is PackedInt32Array:
			site_n += (blueprint_xs as PackedInt32Array).size()

		var building_snap: Variant = SimReads.read(_world_sim, "get_building_snapshot")
		if building_snap is Dictionary:
			var building_dict: Dictionary = building_snap
			var kinds: Variant = building_dict.get("kinds", null)
			if kinds is PackedByteArray:
				var kind_array: PackedByteArray = kinds
				# BuildingKind codes: 1 V7 shelter, 3 M1 hut (both are places to sleep).
				for kind: int in kind_array:
					if kind == 1 or kind == 3:
						shelter_n += 1
			var template_sites: Variant = building_dict.get("template_sites", [])
			if template_sites is Array:
				for site: Dictionary in template_sites:
					if site.get("status") == "building":
						site_n += 1
					elif bool(site.get("complete", false)) and bool(site.get("roofed", false)) and bool(site.get("is_intact", false)):
						shelter_n += 1

	if _shelters_label != null:
		_shelters_label.text = _loc("BUILDING_SHELTER") + " %d" % shelter_n
	if _agents_label != null:
		_agents_label.text = _loc("UI_POPULATION") + " %d" % agent_n
	if _settlements_label != null:
		_settlements_label.text = _loc("HUD_SETTLEMENTS_FMT") % settle_n
		_settlements_label.visible = settle_n >= 2
		_settlements_row.visible = settle_n >= 2
	if _sites_label != null:
		_sites_label.text = _loc("BUILDING_STATE_BUILDING") + " %d" % site_n

	var clock: Dictionary = _snapshot("get_time_snapshot")
	var minutes: int = clampi(roundi(_safe_float(clock.get("time_of_day")) * 60.0), 0, 1439)
	var hour: int = int(minutes / 60.0)
	var time_text: String = "%02d:%02d" % [hour, minutes % 60]
	var date_text: String = _date_label(clock)
	# M1.5: the calendar date replaces the running day counter (it would contradict "봄 2일째");
	# a world without seasons keeps "N일차".
	if date_text.is_empty():
		date_text = _loc("HUD_DAY_FMT") % (int(clock.get("day_index", 0)) + 1)
	_clock_label.text = date_text + " · " + time_text
	var severity: int = int(clock.get("winter_severity", -1))
	_winter_label.visible = severity >= 0 and severity <= 2
	if _winter_label.visible:
		_winter_label.text = _loc(["HUD_WINTER_MILD", "HUD_WINTER_NORMAL", "HUD_WINTER_HARSH"][severity])
	_legacy_food = 0
	var settlement: Dictionary = _snapshot("get_settlement_snapshot")
	var stocks: Variant = settlement.get("food_stocks", null)
	if stocks is PackedInt32Array:
		for amount: int in stocks:
			_legacy_food += amount
	var wood_stocks: Variant = settlement.get("wood_stocks", null)
	var story: Dictionary = _snapshot("get_story")
	_wood_row.visible = story.has("firewood") or wood_stocks is PackedInt32Array
	if story.has("firewood"):
		_wood_label.text = _loc("HUD_STOCKPILE_WOOD") + " %d" % int(story["firewood"])
	elif wood_stocks is PackedInt32Array:
		var wood: int = 0
		for amount: int in wood_stocks:
			wood += amount
		_wood_label.text = _loc("HUD_STOCKPILE_WOOD") + " %d" % wood
	# M1 logs (ItemKind 0) lying in stacks anywhere on the map, to compare with a blueprint's "통나무 n/12".
	var logs: int = 0
	var overlay: Dictionary = _snapshot("get_colony_overlay")
	var item_kinds: Variant = overlay.get("item_kinds", null)
	var item_counts: Variant = overlay.get("item_counts", null)
	_logs_label.visible = item_counts is PackedInt32Array
	if item_kinds is PackedInt64Array and item_counts is PackedInt32Array:
		var log_kind: int = Content.item_role("tree_output")
		for index: int in mini(item_kinds.size(), item_counts.size()):
			if item_kinds[index] == log_kind:
				logs += item_counts[index]
	_logs_label.text = _loc("HUD_LOGS") + " %d" % logs
	var cold_count: int = 0
	var colds: Variant = _snapshot("get_agent_snapshot").get("colds")
	if colds is PackedByteArray:
		for marker: int in colds:
			if marker == 1:
				cold_count += 1
	_cold_label.visible = colds is PackedByteArray
	_cold_label.text = _loc("HUD_COLD") + " %d" % cold_count
	if int(cold_count > 0) != _cold_highlight:
		_cold_highlight = int(cold_count > 0)
		if cold_count > 0:
			_cold_label.add_theme_color_override("font_color", Color("a8c0d0"))
		else:
			_cold_label.remove_theme_color_override("font_color")
	_cold_icon.visible = cold_count > 0
	var berries: int = 0
	var resources: Dictionary = _snapshot("get_resource_snapshot")
	var kinds: Variant = resources.get("kinds", null)
	var amounts: Variant = resources.get("amounts", null)
	if kinds is PackedInt32Array and amounts is PackedInt32Array:
		for index: int in mini(kinds.size(), amounts.size()):
			if kinds[index] == 0 and amounts[index] < 255:
				berries += amounts[index]
	var tallies: Dictionary = _snapshot("get_tallies")
	var deaths: int = 0
	for key: String in DEATH_TALLY_KEYS:
		deaths += int(tallies.get(key, 0))
	_death_total = deaths
	var keys: Array[String] = ["HUD_STOCKPILE_FOOD", "HUD_BERRIES", "UI_BIRTHS", "UI_DEATHS"]
	var values: Array[int] = [_legacy_food, berries, int(tallies.get("births", 0)), deaths]
	for index: int in 4:
		_resource_labels[index].text = _loc(keys[index]) + " %d" % values[index]
	_food_compact.text = _loc("UI1_FOOD_CHIP").format({"stock": _food_stock()})
	_wood_compact.text = _wood_label.text
	_refresh_knowledge()


func _refresh_controls(force: bool = false) -> void:
	var paused: bool = _camera != null and bool(_camera.call("is_paused"))
	var speed: float = _safe_float(_camera.call("get_speed")) if _camera != null else 1.0
	var zoom: float = _camera.zoom.x if _camera != null else 1.0
	if not force and paused == _controls_paused and speed == _display_speed and zoom == _controls_zoom:
		return
	_controls_paused = paused
	_display_speed = speed
	_controls_zoom = zoom
	_speed_label.text = _loc("UI_SPEED_PAUSED") if paused else _loc("HUD_SPEED_FMT") % str(int(speed))
	_speed_compact.text = _speed_label.text
	var speed_icon: Texture2D = Icons.texture("pause" if paused else "speed")
	if _speed_compact.icon != speed_icon:
		_speed_compact.icon = speed_icon
	# M-ART2 (goal §3.6): the camera's zoom step ("확대 ½×").
	_zoom_label.text = _loc("UI_ZOOM").replace("{zoom}", zoom_word(zoom))
	_pause_icon.modulate.a = 1.0 if paused else 0.35


## Keep legacy text accessors current; Goals owns the visible era/risk counters.
func _refresh_knowledge() -> void:
	var tech: Dictionary = _snapshot("get_tech")
	var known: bool = not (tech.get("ids", PackedInt64Array()) as PackedInt64Array).is_empty()
	_era_label.visible = false
	_next_era_label.visible = false
	_risk_button.visible = false
	_warn_label.visible = false
	if not known:
		return
	_era_label.text = KnowledgeText.era_line(_locale, tech)
	# FRAME1 F4: the era and the progress to the next era are always on screen.
	_lower_row.visible = true
	_era_label.visible = true
	_next_era_label.text = KnowledgeText.next_era_line(_locale, tech)
	_next_era_label.visible = not _next_era_label.text.is_empty()
	var at_risk: int = int(tech.get("at_risk", 0))
	_risk_button.text = KnowledgeText.trf(_locale, "M4_HUD_AT_RISK_FMT", {"count": at_risk})
	var colour: Color = RISK_COLOR if at_risk > 0 else QUIET_COLOR
	if colour != _risk_colour:
		_risk_colour = colour
		for state: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			_risk_button.add_theme_color_override(state, colour)
	var first: Dictionary = KnowledgeText.first_at_risk(tech)
	if at_risk > 0 and not first.is_empty():
		_warn_label.text = warning_line(_locale, tech, int(first["id"]), int(first["holder"]))
		_warn_label.visible = true


## "⚠ 문 만들기: 카토만 앎" (`M4_WARN_AT_RISK`) for node `id` and its one holder `holder` (an AgentId).
static func warning_line(locale: Node, tech: Dictionary, id: int, holder: int) -> String:
	var name: String = Names.present(holder, KnowledgeText.language(locale)) if holder >= 0 else KnowledgeText.ltr(locale, "PANEL_FAMILY_NONE")
	return KnowledgeText.trf(locale, "M4_WARN_AT_RISK", {"node": KnowledgeText.node_name(locale, id, tech), "name": name})


## Open the tech map (the badge's action).
func open_tech_map() -> void:
	var panel: Node = get_parent().get_node_or_null("TechPanel") if get_parent() != null else null
	if panel != null and panel.has_method("open"):
		panel.call("open")


## The era line's text (for tests).
func era_text() -> String:
	return _era_label.text if _era_label != null else ""


## The badge's text (for tests).
func risk_text() -> String:
	return _risk_button.text if _risk_button != null else ""


## The warning line's text, "" when hidden (for tests).
func warning_text() -> String:
	return _warn_label.text if _warn_label != null and _warn_label.visible else ""


## The clock word for `hour`: dawn 5–7, day 7–17, evening 17–21, night 21–5 (the former 2D daylight tint's phases).
static func phase_key(hour: int) -> String:
	if hour >= 21 or hour < 5:
		return "HUD_PHASE_NIGHT"
	if hour < 7:
		return "HUD_PHASE_DAWN"
	if hour >= 17:
		return "HUD_PHASE_EVENING"
	return "HUD_PHASE_DAY"


func _snapshot(method: String) -> Dictionary:
	if _world_sim == null:
		return {}
	var value: Variant = SimReads.read(_world_sim, method)
	return value if value is Dictionary else {}


func _loc(key: String) -> String:
	return _locale.ltr(key) if _locale != null else key





## The calendar date, e.g. "3년 차 · 봄 2일째" / "Year 3 · Spring, day 2"; "" without a calendar.
## Bridge contract: year_index and season are zero-based; day_of_season is one-based.
func _date_label(clock: Dictionary) -> String:
	if not clock.has("season") or not clock.has("day_of_season") or int(clock.get("days_per_season", 0)) <= 0:
		return ""
	var season: int = int(clock["season"])
	var day: int = int(clock["day_of_season"])
	var keys: Array[String] = ["HUD_SEASON_SPRING", "HUD_SEASON_SUMMER", "HUD_SEASON_AUTUMN", "HUD_SEASON_WINTER"]
	if season < 0 or season >= keys.size() or day < 1 or day > int(clock["days_per_season"]):
		return ""
	var year: int = maxi(0, int(clock.get("year_index", 0))) + 1
	var season_text: String
	if int(clock.get("winter_severity", -1)) >= 0 and season != 3:
		# From 00:00 to the burn end the night still belongs to the evening's winter; when the day has
		# rolled into spring the year has too, so the night belongs to the previous year.
		if season == 0:
			year = maxi(1, year - 1)
		season_text = _loc("HUD_SEASON_LAST_NIGHT_FMT") % [_loc("HUD_SEASON_WINTER"), int(clock["days_per_season"])]
	else:
		season_text = _loc("HUD_SEASON_DAY_FMT") % [_loc(keys[season]), day]
	var year_text: String = _loc("UI_TIME_YEAR_FMT").format({"year": year}) if clock.has("year_index") else ""
	return season_text if year_text.is_empty() else year_text + " · " + season_text


func _make_cold_icon() -> TextureRect:
	var pixels: Image = Image.create(9, 9, false, Image.FORMAT_RGBA8)
	pixels.fill(Color.TRANSPARENT)
	for coordinate: int in range(1, 8):
		pixels.set_pixel(4, coordinate, Color("a8c0d0"))
		pixels.set_pixel(coordinate, 4, Color("a8c0d0"))
	for coordinate: int in [2, 3, 5, 6]:
		pixels.set_pixel(coordinate, coordinate, Color("a8c0d0"))
		pixels.set_pixel(coordinate, 8 - coordinate, Color("a8c0d0"))
	var icon: TextureRect = TextureRect.new()
	icon.texture = ImageTexture.create_from_image(pixels)
	icon.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	icon.custom_minimum_size = Vector2(18, 18)
	icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return icon


func get_death_total() -> int:
	return _death_total


## The zoom step as the HUD shows it: ¼×, ½×, 1×, 2× (other factors as a decimal).
static func zoom_word(z: float) -> String:
	for pair: Array in [[0.25, "¼×"], [0.5, "½×"], [1.0, "1×"], [2.0, "2×"]]:
		if absf(z - float(pair[0])) < 0.01:
			return str(pair[1])
	return "%.2f×" % z


## The zoom indicator's text (tests).
func zoom_text() -> String:
	return _zoom_label.text if _zoom_label != null else ""
