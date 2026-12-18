# M-UX screen coordinator: controls, alerts, learning, goals and recorded steward commands.
# Direct bridge: get_steward (attach/reset baseline), get_chronicle_since (independent incremental notification cursor).
# Bridge methods through SimReads: get_ui_facts, get_steward, cmd_set_steward, cmd_set_steward_defence and learning facts reads.
extends Control

const KoreanText = preload("res://scripts/ui/mux/korean_text.gd")

const Catalog = preload("res://scripts/ui/mux/controls_catalog.gd")
const Store = preload("res://scripts/ui/mux/settings_store.gd")
const Controls = preload("res://scripts/ui/mux/map_controls.gd")
const Map = preload("res://scripts/ui/mux/minimap.gd")
const Help = preload("res://scripts/ui/mux/help_panel.gd")
const Lessons = preload("res://scripts/ui/mux/learning_helper.gd")
const Goals = preload("res://scripts/ui/mux/goals_panel.gd")
const Settings = preload("res://scripts/ui/mux/settings_panel.gd")
const Alerts = preload("res://scripts/ui/mux/alerts_panel.gd")
const LearningFacts = preload("res://scripts/ui/mux/learning_facts.gd")
const ChronicleText = preload("res://scripts/ui/chronicle_text.gd")
const LessonHighlight = preload("res://scripts/ui/mux/lesson_highlight.gd")
const LegacyLayout = preload("res://scripts/ui/mux/legacy_layout.gd")
const CardPanel = preload("res://scripts/ui/mux/card_panel.gd")
const Icons = preload("res://scripts/ui/hud/ui1_icons.gd")
const THEME = preload("res://assets/ui/worldsim_theme.tres")
const PLAQUE_MIN_WIDTH: float = 560.0
const LEARNING_PANELS: Dictionary = {"AgentInspectorPanel": "person_selected", "PriorityPanel": "priorities_opened", "RoomPanel": "rooms_opened", "TechPanel": "tech_opened", "NeighboursPanel": "neighbours_opened"}
## M-LOOP §1.2d: popup categories — at most one panel per category open at a time.
const LIST_PANELS: Array[String] = ["ChieftainPanel", "ChroniclePanel", "PriorityPanel", "TechPanel", "TeachPanel", "RoomPanel", "FieldPanel", "NeighboursPanel", "MigrantPanel", "TradePanel", "WorkshopPanel"]
const POPUP_PANELS: Array[String] = ["ItemPanel", "CausalPanel", "WhyPanel"]
var store: Store = Store.new()
var catalog: Catalog = Catalog.new()
var controls: Controls
var minimap: Map
var helper: Lessons
var help: Help
var goals: Goals
var settings: Settings
var alerts: Alerts
var cards: CardPanel
var _world: Node
var _camera: Camera2D
var _right: VBoxContainer
var _actions: HBoxContainer
var _steward: OptionButton
var _poll_left: float = 0.0
var _layout_queued: bool = false
var _panel_foreground: bool = false
var _sequence: int = -1
var _chronicle_cursor: int = -1
var _pending_native_resets: int = 0
var _highlight: LessonHighlight
var _why_button: Button
var _help_button: Button
var _goals_button: Button
var _settings_button: Button
var _chieftain_button: Button
var _policy_button: Button
var _legacy: LegacyLayout
var _mux2_profile: bool = OS.get_environment("WORLDSIM_MUX2_PROFILE") == "1"
var _mux2_frame: int = -1
var _mux2_usec: Dictionary = {}


## M-READ: where the "지금 할 일" plaque sits: the strip left of the action row under the topbar, or
## under the action row when that strip is narrower than PLAQUE_MIN_WIDTH; {position, width, factor}
## in screen pixels (width unscaled by factor).
func plaque_slot() -> Dictionary:
	if _actions == null or _legacy == null:
		return {}
	var factor: float = float(store.value("ui_scale"))
	var beside: float = (_actions.position.x - 36) / factor
	# Cap plaque width so it never overlaps the story banner column at x=648 (defect 7).
	var max_beside: float = (636.0 - 12.0) / factor
	beside = minf(beside, max_beside)
	if beside >= PLAQUE_MIN_WIDTH:
		return {"position": Vector2(12, _legacy.top_bottom() + 8), "width": beside, "factor": factor}
	var below: float = _actions.get_global_rect().end.y + 8
	var right: float = cards.position.x if cards != null and cards.visible else alerts.position.x
	return {"position": Vector2(12, below), "width": minf(PLAQUE_MIN_WIDTH, (right - 36) / factor), "factor": factor}


## M-READ: the formatted text of every currently active alert (for plaque deduplication).
func active_alert_texts() -> PackedStringArray:
	if alerts != null and alerts.has_method("active_alert_texts"):
		return alerts.active_alert_texts()
	return PackedStringArray()

func _ready() -> void:
	theme = THEME
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_world = get_node("/root/Main/WorldSim")
	_camera = get_node("/root/Main/Camera2D") as Camera2D
	_legacy = LegacyLayout.new()
	add_child(_legacy)
	_legacy.setup(get_parent())
	_legacy.story_size_changed.connect(_queue_layout)
	_right = VBoxContainer.new()
	_right.name = "MapDock"
	_right.add_theme_constant_override("separation", 8)
	add_child(_right)
	minimap = Map.new()
	minimap.name = "Minimap"
	_right.add_child(minimap)
	minimap.setup(_world, _camera)
	controls = Controls.new()
	controls.name = "MapControls"
	# PLAY0c (D-PLAY0-34): the map controls sit inside the minimap frame, overlaid at its bottom edge.
	controls.size_flags_vertical = Control.SIZE_SHRINK_END
	controls.add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	controls.add_theme_font_size_override("font_size", 12)
	minimap.add_child(controls)
	controls.setup(_camera, catalog)
	helper = Lessons.new()
	helper.name = "LearningHelper"
	helper.setup(store)
	add_child(helper)
	alerts = Alerts.new()
	alerts.name = "Alerts"
	alerts.setup(_world)
	add_child(alerts)
	alerts.minimum_size_changed.connect(_queue_layout)
	# M-LOOP §2.2: decision card panel, above the alerts on the right.
	cards = CardPanel.new()
	cards.name = "CardPanel"
	cards.card_answered.connect(_on_card_answered)
	cards.card_expired.connect(_on_card_expired)
	cards.state_changed.connect(_on_card_state_changed)
	cards.visibility_changed.connect(_sync_foreground)
	cards.roles_requested.connect(_on_roles_requested)
	cards.build_requested.connect(_on_build_requested)
	add_child(cards)
	cards.minimum_size_changed.connect(_queue_layout)
	(cards.get("_column") as Control).minimum_size_changed.connect(_queue_layout)
	_actions = HBoxContainer.new()
	_actions.name = "Actions"
	_actions.add_theme_constant_override("separation", 8)
	add_child(_actions)
	_steward = OptionButton.new()
	_steward.name = "Steward"
	_steward.theme_type_variation = &"MapActionOptionButton"
	_steward.item_selected.connect(_set_steward)
	_actions.add_child(_steward)
	help = Help.new()
	help.name = "Help"
	help.catalog = catalog
	add_child(help)
	goals = Goals.new()
	goals.name = "Goals"
	goals.chapter_completed.connect(_on_chapter_completed)
	add_child(goals)
	settings = Settings.new()
	settings.name = "Settings"
	settings.setup(store)
	add_child(settings)
	settings.defence_toggled.connect(_set_defence)
	settings.extended_toggled.connect(_set_extended)
	for panel: Control in [settings, help, goals]:
		panel.visibility_changed.connect(_sync_foreground)
	_goals_button = _button("GoalsButton", "goals", goals.toggle_panel)
	_why_button = _button("WhyButton", "why", func() -> void: get_node("/root/Main/ColonyView/OrderTool").call("select_why"))
	for entry: Array in [["PrioritiesButton", "priorities", "PriorityPanel", "toggle_visible", "priorities"], ["TechButton", "book", "TechPanel", "open", "tech"], ["NeighboursButton", "people", "NeighboursPanel", "open", "neighbours"]]:
		var button: Button = _button(str(entry[0]), str(entry[1]), _open_panel.bind(str(entry[2]), str(entry[3])))
		button.set_meta("mux_control", str(entry[4]))
	var chieftain := preload("res://scripts/ui/panels/chieftain_panel.gd").new()
	chieftain.name = "ChieftainPanel"
	get_parent().add_child.call_deferred(chieftain)
	_chieftain_button = _button("ChieftainButton", "", _open_panel.bind("ChieftainPanel", "toggle_visible"))
	_policy_button = _button("PolicyButton", "", _open_panel.bind("PolicyPanel", "toggle_visible"))
	_settings_button = _button("SettingsButton", "settings", settings.toggle_panel)
	_help_button = _button("HelpButton", "", help.toggle_panel)
	minimap.map_used.connect(func() -> void: helper.observe("minimap_used"))
	_camera.connect("camera_activity", _camera_activity)
	alerts.alert_activated.connect(func(_id: String) -> void: helper.observe("alerts_used"))
	alerts.jump_requested.connect(jump_to)
	_highlight = LessonHighlight.new()
	add_child(_highlight)
	_highlight.setup(get_parent())
	helper.highlight_requested.connect(_highlight.show_target)
	get_parent().child_entered_tree.connect(_learning_panel_entered)
	get_parent().child_entered_tree.connect(_popup_panel_entered)
	for child: Node in get_parent().get_children():
		_learning_panel_entered(child)
		_popup_panel_entered(child)
	store.changed.connect(_setting_changed)
	get_node("/root/Locale").connect("language_changed", _locale_changed)
	get_viewport().size_changed.connect(_layout)
	_world.connect("world_reset", _world_reset)
	var reads: Node = SimReads.resolve(_world)
	if reads != null:
		reads.connect("world_replaced", _world_replaced)
		reads.connect("new_game_started", _new_game_preferences)
	_locale_changed("")
	_apply_preferences()
	_new_game_preferences()
	_baseline_notifications()
	_layout.call_deferred()

func _button(node_name: String, role: String, action: Callable) -> Button:
	var button: Button = Button.new()
	button.name = node_name
	button.theme_type_variation = &"UI1Chip"
	if not role.is_empty():
		button.icon = Icons.texture(role)
	button.pressed.connect(action)
	_actions.add_child(button)
	return button

func _open_panel(node_name: String, method: String) -> void:
	var panel: Node = get_parent().get_node_or_null(node_name)
	if panel != null:
		panel.call(method)

func _locale_changed(_language: String) -> void:
	var selected: int = _steward.selected
	_steward.clear()
	for key: String in ["MUX_STEWARD_ALL", "MUX_STEWARD_HOUSING", "MUX_STEWARD_FOOD", "MUX_STEWARD_OFF"]:
		_steward.add_item(_loc(key))
	_steward.add_separator()
	_steward.add_item(_loc("MUX_STEWARD_DEFENCE"))
	_steward.get_popup().set_item_as_checkable(5, true)
	_steward.select(clampi(selected, 0, 3))
	_why_button.toggle_mode = true
	_why_button.text = _loc("MUX_WHY")
	_why_button.tooltip_text = catalog.tooltip("why")
	_steward.tooltip_text = _loc("MUX_STEWARD_TIP")
	_help_button.text = _loc("UI1_HELP_CHIP")
	_help_button.tooltip_text = catalog.tooltip("help")
	_goals_button.text = _loc("MUX_GOALS_TITLE")
	_goals_button.tooltip_text = catalog.tooltip("goals")
	_settings_button.text = _loc("MUX_SETTINGS_TITLE")
	_chieftain_button.text = _loc("M2_TITLE")
	_policy_button.text = _loc("PLAY0_POLICY_BUTTON")
	_policy_button.tooltip_text = _loc("PLAY0_POLICY_TITLE")
	_settings_button.tooltip_text = _loc("MUX_SETTINGS_TITLE")
	for child: Node in _actions.get_children():
		if child is Button and child.has_meta("mux_control"):
			(child as Button).tooltip_text = catalog.tooltip(str(child.get_meta("mux_control")))
			for entry: Dictionary in catalog.entries:
				if str(entry["id"]) == str(child.get_meta("mux_control")):
					(child as Button).text = _loc(str(entry["text_key"]))
	_layout.call_deferred()

## Container minimums settle after rebuilt/localized card children are laid out.
func _queue_layout() -> void:
	if _layout_queued:
		return
	_layout_queued = true
	_flush_layout.call_deferred()


func _flush_layout() -> void:
	_layout_queued = false
	_layout()


func _layout() -> void:
	if not _mux2_profile:
		_layout_widgets()
		return
	var started: int = Time.get_ticks_usec()
	_layout_widgets()
	_mux2_record("layout", Time.get_ticks_usec() - started)

func _layout_widgets() -> void:
	if _right == null:
		return
	var area: Vector2 = get_viewport_rect().size
	var factor: float = float(store.value("ui_scale"))
	_legacy.apply_scale(factor, area)
	_right.size = Vector2.ZERO
	_actions.size = Vector2.ZERO
	var actions_factor: float = minf(factor, (area.x - 24) / maxf(1, _actions.get_combined_minimum_size().x))
	_actions.scale = Vector2.ONE * actions_factor
	helper.size = Vector2.ZERO
	_right.position = Vector2(area.x - _right.get_combined_minimum_size().x * factor - 12, _legacy.bar_top() - _right.get_combined_minimum_size().y * factor - 12)
	_actions.position = Vector2(area.x - _actions.get_combined_minimum_size().x * actions_factor - 12, _legacy.top_bottom() + 8)
	# Containers cannot shrink below their content minimum. Keep the entire card stack
	# visible, and use a separate column beside the map dock when it cannot fit above it.
	var cards_top: float = _actions.position.y + _actions.get_combined_minimum_size().y * actions_factor + 8
	var story_height: float = _legacy.story_height()
	var story_reserve: float = story_height + 8 if story_height > 0 else 0.0
	var stack_right: float = area.x - 12
	var stack_bottom: float = _right.position.y - 12
	if cards != null and cards.visible:
		cards.clip_contents = false
		cards.custom_minimum_size.y = 0
		# PLAY0c: the collapsed header line is as narrow as the alerts below it; expanded cards get 600.
		cards.size.x = minf(600.0 if cards.is_expanded() else alerts.get_combined_minimum_size().x, (area.x - 24) / factor)
		var natural: Vector2 = Vector2(cards.size.x, cards.content_height())
		alerts.set_available_height(120.0)
		var alert_reserve: float = maxf(160.0, alerts.get_combined_minimum_size().y) * factor
		if cards_top + natural.y * factor + 8 + story_reserve + alert_reserve > stack_bottom:
			stack_right = _right.position.x - 12
			stack_bottom = _legacy.bar_top() - 12
		cards.size.y = maxf(0.0, minf(natural.y, (stack_bottom - cards_top - 8 - story_reserve - alert_reserve) / factor))
		cards.scale = Vector2.ONE * factor
		cards.position = Vector2(stack_right - cards.size.x * factor, cards_top)
		cards_top = cards.position.y + cards.size.y * factor + 8
	_legacy.set_story_slot(cards_top, _right.position.x - 12)
	cards_top += story_reserve
	alerts.set_available_height((stack_bottom - cards_top) / factor)
	alerts.size = alerts.get_combined_minimum_size()
	alerts.position = Vector2(stack_right - alerts.size.x * factor, cards_top)
	var bottom: float = _legacy.bar_top() - 64
	helper.position = Vector2(12, bottom - helper.get_combined_minimum_size().y * factor)
	_legacy.set_content_top(alerts.position.y)
	_legacy.apply_scale(factor, area, minf(alerts.position.x, _right.position.x) - 12)
	var plaque: Node = get_node_or_null("../TaskPlaque")
	if plaque != null and plaque.is_node_ready():
		plaque.call("_place")
	_sync_foreground()
	for panel: Control in [help, goals, settings]:
		if panel.visible:
			panel.call("center_in_viewport")

func _camera_activity(action: String) -> void:
	var events: Dictionary = {"pan": "camera_moved", "zoom": "camera_zoomed", "speed": "speed_changed"}
	if events.has(action):
		helper.observe(str(events[action]))

func _setting_changed(_key: String, _value: Variant) -> void:
	_apply_preferences()

func _apply_preferences() -> void:
	_camera.call("set_edge_pan", bool(store.value("edge_pan")))
	_camera.call("set_invert_pan", bool(store.value("invert_pan")))
	var factor: float = float(store.value("ui_scale"))
	for panel: Control in [helper, alerts, help, goals, settings, _right, _actions, cards]:
		if panel != null:
			panel.scale = Vector2.ONE * factor
	_layout.call_deferred()

## M-LOOP §2.3: chapter completion → toast + presentation-side chronicle entry.
func _on_card_answered(_card_id: String, card_title: String, option_text: String) -> void:
	_add_chronicle_line(_loc("LOOP_CARD_ANSWERED_FMT").format({"card": card_title, "option": option_text}))


func _on_build_requested() -> void:
	var bar: Node = get_parent().get_node_or_null("OrderBar")
	if bar != null:
		bar.call("open_build_menu")


## Open the selected caravan's existing review UI; only its confirmation sends trade orders.
func open_card_trade(caravan_id: int, card_id: String = "") -> bool:
	var panel: Control = get_parent().get_node_or_null("TradePanel") as Control
	if panel == null or not panel.has_method("open_caravan"):
		return false
	panel.call("open_caravan", caravan_id, card_id)
	return panel.is_visible_in_tree() and int(panel.call("shown_caravan")) == caravan_id


func _on_roles_requested() -> void:
	var panel: Node = get_parent().get_node_or_null("PriorityPanel")
	if panel != null:
		panel.call("open_roles")


func _on_card_expired(_card_id: String, card_title: String) -> void:
	_add_chronicle_line(_loc("LOOP_CARD_EXPIRED_STEWARD").format({"card": card_title}))


## Presentation-side chronicle entry (not sim-side, not hashed).
func _add_chronicle_line(text: String) -> void:
	var chronicle: Node = get_parent().get_node_or_null("ChroniclePanel")
	if chronicle != null and chronicle.has_method("add_presentation_entry"):
		chronicle.call("add_presentation_entry", text)


func _on_chapter_completed(chapter_id: String) -> void:
	var title: String = ""
	for ch: Dictionary in goals.chapters:
		if str(ch.get("id", "")) == chapter_id:
			title = _loc(str(ch.get("title_key", "")))
			break
	var entry_text: String = _loc("LOOP_CHRON_CHAPTER_COMPLETE").format({"chapter": title})
	# Toast.
	var bar: Node = get_parent().get_node_or_null("OrderBar")
	if bar != null and bar.has_method("show_toast"):
		bar.call("show_toast", entry_text)
	# Presentation-side chronicle entry (not sim-side, not hashed).
	var chronicle: Node = get_parent().get_node_or_null("ChroniclePanel")
	if chronicle != null and chronicle.has_method("add_presentation_entry"):
		chronicle.call("add_presentation_entry", entry_text)


func _set_steward(index: int) -> void:
	if index == 5:
		var current: Dictionary = SimReads.read(_world, "get_steward")
		_set_defence(not bool(current.get("defence_enabled", true)))
		_steward.select(int(current.get("scope", 0)) if bool(current.get("enabled", false)) else 3)
		return
	SimReads.mutate(_world, "cmd_set_steward", [index != 3, index if index < 3 else 0])
	_poll_left = 0.0

func _set_defence(on: bool) -> void:
	SimReads.mutate(_world, "cmd_set_steward_defence", [on])
	_poll_left = 0.0

## M-LOOP: "집사가 더 많이" toggle (cmd_set_steward_extended).
func _set_extended(on: bool) -> void:
	SimReads.mutate(_world, "cmd_set_steward_extended", [on])
	_poll_left = 0.0

func _world_replaced() -> void:
	_pending_native_resets += 1
	_baseline_notifications()
	_poll_left = 0.0

func _world_reset() -> void:
	if _pending_native_resets > 0:
		_pending_native_resets -= 1
		return
	# Direct bridge replacement fallback; normal UI commands use SimReads receipts.
	_baseline_notifications()
	_poll_left = 0.0

func _baseline_notifications() -> void:
	var state: Dictionary = _world.get_steward()
	var page: Dictionary = _world.get_chronicle_since(0, 1)
	_sequence = int(state.get("sequence", 0))
	_chronicle_cursor = int(page.get("total", 0))
	var bar: Node = get_parent().get_node_or_null("OrderBar")
	if bar != null:
		bar.call("clear_background_toasts")

func _new_game_preferences() -> void:
	if not bool(store.value("steward_default")) and _world.has_method("cmd_set_steward"):
		SimReads.mutate(_world, "cmd_set_steward", [false, 0])

func _process(delta: float) -> void:
	if not _mux2_profile:
		_process_hud(delta)
		return
	var started: int = Time.get_ticks_usec()
	_process_hud(delta)
	_mux2_record("process", Time.get_ticks_usec() - started)

## Read-only frame-local inclusive spans; facts/layout/steward overlap whole process.
func mux2_frame_timings() -> Dictionary:
	if not _mux2_profile: return {"status": "DISABLED"}
	_mux2_sync_frame()
	return {"status": "MEASURED", "frame": _mux2_frame, "usec": _mux2_usec.duplicate()}

func _mux2_sync_frame() -> void:
	var frame: int = Engine.get_process_frames()
	if frame != _mux2_frame:
		_mux2_frame = frame
		_mux2_usec = {"process": 0, "steward": 0, "facts": 0, "learning": 0, "layout": 0}

func _mux2_record(metric: String, elapsed: int) -> void:
	_mux2_sync_frame()
	_mux2_usec[metric] = int(_mux2_usec.get(metric, 0)) + elapsed

func _process_hud(delta: float) -> void:
	_sync_foreground()
	_poll_left -= delta
	if _poll_left > 0.0:
		return
	_poll_left = 0.5
	var started: int = Time.get_ticks_usec() if _mux2_profile else 0
	var state: Dictionary = {}
	if _world.has_method("get_steward"):
		state = SimReads.read(_world, "get_steward")
		ChronicleText.steward_labels = state.get("rules", {})
		_steward.select(int(state.get("scope", 0)) if bool(state.get("enabled", false)) else 3)
		_steward.get_popup().set_item_checked(5, bool(state.get("defence_enabled", true)))
		settings.set_defence_state(bool(state.get("defence_enabled", true)))
		settings.set_extended_state(bool(state.get("extended", false)))
		_poll_steward_notifications(state)
	if _mux2_profile:
		_mux2_record("steward", Time.get_ticks_usec() - started)
		started = Time.get_ticks_usec()
	_why_button.set_pressed_no_signal(bool(get_node("/root/Main/ColonyView/OrderTool").get("why_selecting")))
	var facts: Dictionary = LearningFacts.collect(_world, state)
	if _mux2_profile:
		_mux2_record("facts", Time.get_ticks_usec() - started)
		started = Time.get_ticks_usec()
	helper.update_facts(facts)
	goals.update_facts(facts)
	if _mux2_profile: _mux2_record("learning", Time.get_ticks_usec() - started)
	var drafted: Dictionary = SimReads.read(_world, "get_drafted")
	if not drafted.get("ids", PackedInt64Array()).is_empty():
		helper.observe("drafted")
	_layout()
	_sync_foreground()

func _sync_foreground() -> void:
	if not is_instance_valid(helper) or not is_instance_valid(_highlight):
		return
	var menu_open: bool = false
	var bar: Node = get_parent().get_node_or_null("OrderBar")
	if bar != null:
		for child: Node in bar.get_children():
			if child is PanelContainer and child.name in [&"BuildMenu", &"DigMenu"] and child.is_visible_in_tree():
				menu_open = true
	var panel_open: bool = settings.is_visible_in_tree() or help.is_visible_in_tree() or goals.is_visible_in_tree()
	for panel_name: String in LIST_PANELS + POPUP_PANELS + ["AgentInspectorPanel"]:
		var panel: Control = get_parent().get_node_or_null(NodePath(panel_name)) as Control
		if panel != null and panel.is_visible_in_tree():
			panel_open = true
	# Visibility is derived from live cards, including cards added/expired behind a foreground panel.
	cards.visible = not panel_open and cards.has_active_cards()
	alerts.visible = not panel_open
	_right.visible = not panel_open
	var plaque: Control = get_parent().get_node_or_null("TaskPlaque") as Control
	var panel_closed: bool = _panel_foreground and not panel_open
	_panel_foreground = panel_open
	if plaque != null:
		if not plaque.visibility_changed.is_connected(_sync_foreground):
			plaque.visibility_changed.connect(_sync_foreground)
		if panel_open:
			plaque.hide()
		elif panel_closed:
			plaque.call("refresh_cards")
	var story: Control = get_parent().get_node_or_null("StoryBanner/Column") as Control
	# An empty banner (only the separation between its empty rows) covers nothing; decision-card art can push it down here.
	var story_shows: bool = story != null and story.get_node("Content").get_children().any(func(row: Node) -> bool: return row is Control and row.visible and row.get_combined_minimum_size().y > 0.0)
	var story_over_helper: bool = story_shows and story.is_visible_in_tree() and story.get_global_rect().intersects(helper.get_global_rect())
	helper.set_overlay_obscured(menu_open or panel_open or story_over_helper)
	_highlight.visible = not menu_open and not panel_open and not help.visible and not goals.visible and not settings.visible

## M-LOOP §1.2d: watch panels entering the tree for popup stacking enforcement.
func _popup_panel_entered(node: Node) -> void:
	if not node is Control:
		return
	var node_name: String = str(node.name)
	if node_name in LIST_PANELS or node_name in POPUP_PANELS or node_name == "AgentInspectorPanel":
		var panel: Control = node as Control
		var enforce: Callable = _enforce_popup_limit.bind(panel)
		if panel.is_node_ready():
			if not panel.visibility_changed.is_connected(enforce):
				panel.visibility_changed.connect(enforce)
		else:
			panel.ready.connect(func() -> void:
				if not panel.visibility_changed.is_connected(enforce):
					panel.visibility_changed.connect(enforce), CONNECT_ONE_SHOT)


## M-LOOP §1.2d: when a panel becomes visible, close other panels in the same category.
func _enforce_popup_limit(panel: Control) -> void:
	_sync_foreground()
	_layout.call_deferred()
	if not panel.is_visible_in_tree():
		return
	var node_name: String = str(panel.name)
	var category: Array[String] = []
	if node_name in LIST_PANELS:
		category = LIST_PANELS
	elif node_name in POPUP_PANELS:
		category = POPUP_PANELS
	else:
		return
	for sibling_name: String in category:
		if sibling_name == node_name:
			continue
		var sibling: Control = get_parent().get_node_or_null(NodePath(sibling_name)) as Control
		if sibling != null and sibling.is_visible_in_tree():
			sibling.hide()


func _learning_panel_entered(node: Node) -> void:
	if not node is Control or not LEARNING_PANELS.has(str(node.name)):
		return
	var panel: Control = node as Control
	# Deferred legacy panels hide during _ready; do not record their initial default visibility.
	var connect_panel: Callable = _watch_learning_panel.bind(panel)
	if panel.is_node_ready():
		_watch_learning_panel(panel)
	elif not panel.ready.is_connected(connect_panel):
		panel.ready.connect(connect_panel, CONNECT_ONE_SHOT)

func _watch_learning_panel(panel: Control) -> void:
	var observe_panel: Callable = _learning_panel_visibility_changed.bind(panel)
	if not panel.visibility_changed.is_connected(observe_panel):
		panel.visibility_changed.connect(observe_panel)
	_learning_panel_visibility_changed(panel)

func _learning_panel_visibility_changed(panel: Control) -> void:
	if panel.is_visible_in_tree():
		helper.observe(str(LEARNING_PANELS[str(panel.name)]))

func jump_to(target: Dictionary) -> void:
	_camera.call("center_on_tile", Vector2i(int(target.get("x", 0)), int(target.get("y", 0))))
	var kind: String = str(target.get("kind", ""))
	if kind in ["person", "household"]:
		var inspector: Node = get_parent().get_node_or_null("AgentInspectorPanel")
		if inspector != null:
			inspector.call("show_person", int(target.get("id", -1)))
	elif kind in ["technique", "knowledge"]:
		var panel: Node = get_parent().get_node_or_null("TechPanel")
		if panel != null:
			panel.call("open")
			panel.call("select_node", int(target.get("node_id", target.get("id", -1))))
	elif kind == "room":
		var panel: Node = get_parent().get_node_or_null("RoomPanel")
		if panel != null:
			panel.call("display_room", int(target.get("id", -1)))
	elif kind == "forecast":
		# PLAY0a: the forecast alert opens the forecast with its levers (reserve, migrants).
		var policy_panel: Node = get_parent().get_node_or_null("PolicyPanel")
		if policy_panel != null:
			policy_panel.call("open")
	elif kind in ["migrant", "trader"]:
		var panel: Node = get_parent().get_node_or_null("MigrantPanel" if kind == "migrant" else "TradePanel")
		if panel != null:
			panel.call("open_wave" if kind == "migrant" else "open_caravan", int(target.get("id", -1)))
	else:
		pass # Tile alerts navigate; opening an explanation requires an explicit why action.

func _loc(key: String) -> String:
	return KoreanText.words(str(get_node("/root/Locale").call("ltr", key)))

func _poll_steward_notifications(state: Dictionary) -> void:
	var sequence: int = int(state.get("sequence", 0))
	# Defence appends chronicle rows independently of the basic-order sequence.
	# The paged cursor, not sequence equality, determines which notifications are new.
	var page: Dictionary = _world.get_chronicle_since(maxi(0, _chronicle_cursor), 1 if _chronicle_cursor < 0 else 512)
	if _chronicle_cursor < 0 or sequence < _sequence:
		# Attach/load baseline: old save history is already available in ChroniclePanel.
		_baseline_notifications()
		return
	var bar: Node = get_parent().get_node_or_null("OrderBar")
	if bar == null:
		return # Retain the cursor until a destination exists.
	var labels: Dictionary = state.get("rules", {})
	for row: Dictionary in ChronicleText.rows(page):
		if int(row.get("kind", -1)) == 46:
			bar.call("queue_background_toast", _loc("MUX_STEWARD_DEFENCE_ACTION").format({"count": int(row.get("value", 0))}), int(row.get("index", 0)))
			continue
		if int(row.get("kind", -1)) != 45 or int(row.get("value", -1)) <= _sequence:
			continue
		_sequence = int(row["value"])
		var key: String = str(labels.get(int(row["cause"]), "UI_UNKNOWN"))
		if key.strip_edges().is_empty():
			key = "UI_UNKNOWN"
		bar.call("queue_background_toast", _loc("MUX_STEWARD_ACTION") + " " + _loc(key), _sequence)
	_chronicle_cursor = int(page.get("next", _chronicle_cursor))
	if _chronicle_cursor >= int(page.get("total", _chronicle_cursor)):
		_sequence = sequence


func _on_card_state_changed() -> void:
	var plaque: Node = get_node_or_null("../TaskPlaque")
	if plaque == null:
		return
	if plaque.is_node_ready():
		plaque.call("refresh_cards")
	else:
		plaque.call_deferred("refresh_cards")
