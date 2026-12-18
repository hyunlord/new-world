# chronicle_panel.gd (UI/ChroniclePanel in scenes/main.tscn): C-toggled world chronicle feed; pages new entries on
#   tick changes and drains backlog one page per frame, even hidden; keeps the last 60 visible notable rows.
#   assets/ui/chronicle_feed.json controls kind visibility before retention; personal records and Why remain unfiltered.
#   NOTABLE lists every kind the feed supports (M3 adds 23 RoomFormed; M4 adds 24 ToolBroke, 25 KnowledgeLearned,
#   26 KnowledgeDiscovered, 27 KnowledgeAtRisk, 28 KnowledgeLost).
# M-READ: consecutive entries with the same kind and cause kind within one in-game day group into one
#   line with a count; clicking a group lists its entries and highlights their subjects on the map.
#   Grouping rules live in assets/ui/chronicle_grouping.json.
# M4: a KnowledgeLost row from the last day shows the
#   toast "기술 소실: 문 만들기 (마지막: 카토)" on the order bar (UI/OrderBar show_toast).
# M5 (goal 3.4–3.5): NOTABLE adds 29–37 (pressures, hunts, fights, breakdowns, drafts, wolves, illness); an entry
#   with a cause link ends in "→ 왜?", whose click opens the chain (UI/WhyPanel, why_panel.gd, created here beside
#   this node); a Drafted row with cause 2 from the last day toasts "카토: 너무 지쳐 소집에서 빠짐". Filters under the
#   title: the kind group (전체 / 압력 / 사냥·늑대 / 다툼·기분 / 지식 / 삶) and "고른 사람만" (the inspector's person).
#   Once a year is over, a header line sums it up (get_year_summary of the last complete year: births, deaths,
#   pressures, discoveries, quarrels, deer and wolves).
# M5.5 (goal §9): NOTABLE adds 38–44 (migrants arrived, joined, declined; traders arrived, traded, left; eureka; the
#   eureka in the 지식 filter); neighbours are named from get_neighbours (NeighbourText.observe before each refresh);
#   the year line adds migrants joined, trades and eurekas.
# Bridge methods: get_chronicle_since, get_year_summary (direct); via SimReads get_time_snapshot, get_world_info,
#   get_neighbours; signal world_reset.
extends Control

const KoreanText = preload("res://scripts/ui/mux/korean_text.gd")
const PanelTooltips = preload("res://scripts/ui/panels/panel_tooltips.gd")
const ArtUI = preload("res://scripts/ui/panels/art_ui.gd")
const Icons = preload("res://scripts/ui/hud/ui1_icons.gd")
const Chronicle = preload("res://scripts/ui/chronicle_text.gd")
const Names = preload("res://scripts/ui/person_names.gd")
const WhyPanel = preload("res://scripts/ui/panels/why_panel.gd")
const StoryText = preload("res://scripts/ui/story_text.gd")
const NeighbourText = preload("res://scripts/ui/neighbour_text.gd")
const FEED_PATH: String = "res://assets/ui/chronicle_feed.json"
const GROUPING_PATH: String = "res://assets/ui/chronicle_grouping.json"
const NOTABLE: Array[int] = [0, 2, 11, 13, 14, 15, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
	38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65]
## M5: the kind groups of the filter (0 = all): 압력, 사냥·늑대, 다툼·기분, 지식, 삶 (every other notable kind).
const FILTER_KEYS: Array[String] = ["M5_FILTER_ALL", "M5_FILTER_PRESSURE", "M5_FILTER_HUNT", "M5_FILTER_MOOD", "M5_FILTER_KNOWLEDGE", "M5_FILTER_LIFE"]
const FILTER_KINDS: Array = [[], [29, 30, 36, 37], [31, 34, 35], [19, 32, 33], [24, 25, 26, 27, 28, 44, 59], []]
const GROWTH_FILTER: int = 6
const GROWTH_KINDS: Array[int] = [12, 14, 22, 23, 54, 59, 60, 70, 71, 72, 73]
const FEED_LIMIT: int = 60
const CARD_SIZE: Vector2 = Vector2(500, 296)
## M5: the Drafted kind and its "left the draft at a critical need" cause.
const DRAFTED_KIND: int = 34
const SELF_UNDRAFT: int = 2
## M4: a KnowledgeLost row toasts only when it is at most this many ticks old (a reload pages old rows too).
const LOSS_TOAST_TICKS: int = 1440
var _world: Node
var _locale: Node
var _panel: PanelContainer
var _content: VBoxContainer
var _title: Label
var _collapse_button: Button
var _body: RichTextLabel
var _body_padding: StyleBoxEmpty
var _next: int = 0
var _total: int = 0
var _tick: int = -1
var _language: String = ""
var _entries: Array[Dictionary] = []
var _growth_entries: Array[Dictionary] = []
var _pending_porter: Dictionary = {}
var _unknown_kinds: int = 0
var _feed_visibility: Dictionary = {}
## M5: the filter (kind group index, the inspector's person only) and the year-summary header.
var _filter: int = 0
var _person_only: bool = false
var _filter_box: OptionButton
var _person_button: Button
var _growth_button: Button
var _year_label: Label
var _year_shown: int = -1
var _year_key: int = -2
## M-READ: grouping rules loaded from chronicle_grouping.json.
var _grouping_rules: Dictionary = {}
var _groups: Dictionary = {}
var _expanded_groups: Dictionary = {}
var _highlighted_group_id: String = ""
## M-READ: subjects highlighted on the map from an expanded group (cleared on close or new group).
var _highlighted_subjects: PackedInt64Array = PackedInt64Array()
## M-LOOP §2.5: notable/all toggle; default shows only notable kinds.
var _show_all: bool = false
var _notable_kinds: Array[int] = []
var _notable_button: Button = null

func _ready() -> void:
	if not configure_feed_visibility(JSON.parse_string(FileAccess.get_file_as_string(FEED_PATH))):
		push_error("Invalid chronicle feed configuration: " + FEED_PATH)
	var grouping_raw: Variant = JSON.parse_string(FileAccess.get_file_as_string(GROUPING_PATH))
	if grouping_raw is Dictionary:
		_grouping_rules = grouping_raw
	_world = get_node_or_null("/root/Main/WorldSim")
	_locale = get_node_or_null("/root/Locale")
	if _world != null:
		_world.connect("world_reset", _reset)
	position = Vector2(12, 124)
	size = CARD_SIZE
	mouse_filter = Control.MOUSE_FILTER_STOP
	_panel = ArtUI.panel(self, Rect2(Vector2.ZERO, size))
	var box := VBoxContainer.new()
	_panel.add_child(box)
	var header_chip := PanelContainer.new()
	header_chip.add_theme_stylebox_override("panel", get_theme_stylebox("normal", "UI1Group"))
	box.add_child(header_chip)
	var header := HBoxContainer.new()
	header_chip.add_child(header)
	var book := TextureRect.new()
	book.texture = Icons.texture("book")
	book.custom_minimum_size = Vector2(24, 24)
	book.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	book.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	book.mouse_filter = Control.MOUSE_FILTER_IGNORE
	header.add_child(book)
	_title = Label.new()
	_title.theme_type_variation = &"Heading"
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(_title)
	_collapse_button = Button.new()
	_collapse_button.name = "CollapseChronicle"
	_collapse_button.theme_type_variation = &"UI1Chip"
	_collapse_button.flat = true
	_collapse_button.toggle_mode = true
	_collapse_button.toggled.connect(_set_collapsed)
	header.add_child(_collapse_button)
	_content = VBoxContainer.new()
	box.add_child(_content)
	_content.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var filters: HBoxContainer = HBoxContainer.new()
	filters.add_theme_constant_override("separation", 8)
	_content.add_child(filters)
	_filter_box = OptionButton.new()
	PanelTooltips.attach(_filter_box, "chronicle", "MUX_TIP_CHRONICLE_FILTER")
	_filter_box.name = "KindFilter"
	_filter_box.focus_mode = Control.FOCUS_NONE
	_filter_box.item_selected.connect(set_filter)
	filters.add_child(_filter_box)
	_growth_button = Button.new()
	_growth_button.name = "GrowthFilter"
	_growth_button.theme_type_variation = &"UI1Chip"
	_growth_button.toggle_mode = true
	_growth_button.toggled.connect(_toggle_growth)
	filters.add_child(_growth_button)
	_person_button = Button.new()
	PanelTooltips.attach(_person_button, "chronicle")
	_person_button.name = "PersonFilter"
	_person_button.toggle_mode = true
	_person_button.focus_mode = Control.FOCUS_NONE
	_person_button.toggled.connect(set_person_only)
	filters.add_child(_person_button)
	# M-LOOP §2.5: notable/all toggle — default shows only notable kinds.
	_notable_button = Button.new()
	_notable_button.name = "NotableFilter"
	PanelTooltips.attach(_notable_button, "chronicle", "MUX_TIP_CHRONICLE_FILTER")
	_notable_button.toggle_mode = true
	_notable_button.focus_mode = Control.FOCUS_NONE
	_notable_button.set_pressed_no_signal(not _show_all)
	_notable_button.toggled.connect(_toggle_notable)
	filters.add_child(_notable_button)
	_year_label = Label.new()
	_year_label.name = "YearSummary"
	_year_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_year_label.hide()
	_content.add_child(_year_label)
	_body = RichTextLabel.new()
	_body.autowrap_mode = TextServer.AUTOWRAP_WORD
	_body.bbcode_enabled = true
	_body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.meta_clicked.connect(_follow_link)
	_content.add_child(_body)
	Names.prepare_rich_text(_body)
	_body_padding = StyleBoxEmpty.new()
	_body_padding.content_margin_top = 4.0
	_body.add_theme_stylebox_override("normal", _body_padding)
	_body.resized.connect(_fit_body_lines)
	_refresh()
	hide()
	if get_parent() != null and get_parent().get_node_or_null("WhyPanel") == null:
		var why: Control = WhyPanel.new()
		why.name = "WhyPanel"
		get_parent().add_child.call_deferred(why)

func _process(_delta: float) -> void:
	if _world == null or not _world.has_method("get_chronicle_since"):
		return
	var clock: Dictionary = SimReads.read(_world, "get_time_snapshot")
	var now: int = int(clock.get("tick", 0))
	var changed: bool = now != _tick or _next < _total
	if changed:
		_tick = now
		# One page per frame while behind, including paused loads. Preserve the delivered cursor.
		var page: Dictionary = _world.call("get_chronicle_since", _next, 512)
		_next = int(page.get("next", _next))
		_total = int(page.get("total", _next))
		var unknown_before: int = _unknown_kinds
		for row: Dictionary in Chronicle.rows(page):
			_ingest_row(row)
		if _unknown_kinds != unknown_before:
			print_debug("Chronicle skipped unknown kinds: ", _unknown_kinds)
	if visible and (changed or Chronicle.language(_locale) != _language):
		_refresh()

## Initialize presentation policy before ingestion. Unspecified kinds retain the notable-kind default.
## Invalid documents leave the previous policy intact; no simulation records are changed.
## M-LOOP §2.5: schema 2 adds notable_kinds and routine_kinds arrays.
func configure_feed_visibility(raw: Variant) -> bool:
	if not raw is Dictionary:
		return false
	var document: Dictionary = raw
	var version: int = int(document.get("schema_version", 0))
	if version < 1 or version > 2 or not document.get("kind_visibility") is Dictionary:
		return false
	var rules: Dictionary = document["kind_visibility"]
	for key: Variant in rules:
		if not key is String or not str(key).is_valid_int() or int(key) < 0 or str(int(key)) != str(key) or not rules[key] is bool:
			return false
	_feed_visibility = rules.duplicate()
	# M-LOOP §2.5: load notable_kinds for the default feed filter.
	if version >= 2:
		_notable_kinds.clear()
		var notable_raw: Variant = document.get("notable_kinds", [])
		if notable_raw is Array:
			for k: Variant in notable_raw:
				if k is int or k is float:
					_notable_kinds.append(int(k))
	return true

func keeps_kind(kind: int) -> bool:
	return kind >= 0 and kind <= Chronicle.LAST_KIND and bool(_feed_visibility.get(str(kind), kind in NOTABLE))

func _ingest_row(row: Dictionary) -> void:
	var kind: int = int(row["kind"])
	if kind != 18:
		_pending_porter = {}
		if kind > Chronicle.LAST_KIND:
			_unknown_kinds += 1
		elif kind in NOTABLE or _feed_visibility.has(str(kind)):
			if keeps_kind(kind):
				_remember_row(row)
			# Notification delivery is independent of feed presentation.
			if kind == 28 and int(row.get("tick", 0)) >= _tick - LOSS_TOAST_TICKS:
				_toast_loss(row)
			elif kind == 79 and int(row.get("tick", 0)) >= _tick - LOSS_TOAST_TICKS:
				_toast_text(Chronicle.refusal_sentence(row, _locale, true))
			elif kind == DRAFTED_KIND and int(row.get("cause", -1)) == SELF_UNDRAFT and int(row.get("tick", 0)) >= _tick - LOSS_TOAST_TICKS:
				_toast_text(Chronicle.self_undraft_plain(row, _locale))
		return
	if not keeps_kind(kind):
		_pending_porter = {}
		return
	var same_trip: bool = not _pending_porter.is_empty()
	for key: String in ["tick", "settlement", "settlement2", "cause"]:
		if row[key] != _pending_porter.get(key, -1):
			same_trip = false
	if same_trip:
		_pending_porter["porter_count"] = int(_pending_porter["porter_count"]) + 1
		_pending_porter["value"] = int(_pending_porter["value"]) + int(row["value"])
	else:
		_pending_porter = row.duplicate()
		_pending_porter["porter_count"] = 1
		_remember_row(_pending_porter)


func _remember_row(row: Dictionary) -> void:
	_entries.append(row)
	if _entries.size() > FEED_LIMIT:
		_entries.pop_front()
	# Keep older growth events reachable after frequent routine events fill the main feed.
	if int(row["kind"]) in GROWTH_KINDS:
		_growth_entries.append(row)
		if _growth_entries.size() > FEED_LIMIT:
			_growth_entries.pop_front()

## M4: the loss toast on the order bar.
func _toast_loss(row: Dictionary) -> void:
	_toast_text(Chronicle.lost_plain(row, _locale))

## The order bar's toast (M4 loss, M5 self-undraft).
func _toast_text(text: String) -> void:
	var bar: Node = get_node_or_null("../OrderBar")
	if bar != null and bar.has_method("show_toast"):
		bar.call("show_toast", text)


## M-LOOP §2.3: inject a presentation-only line (e.g. chapter completion) into the chronicle feed.
## These entries are not saved, not hashed; they are rebuilt in _entries and rendered as text.
func add_presentation_entry(text: String) -> void:
	var tick: int = _tick if _tick >= 0 else 0
	_remember_row({"kind": -1, "tick": tick, "_presentation_text": text, "subject": -1})
	if visible:
		_refresh()

func _refresh() -> void:
	_language = Chronicle.language(_locale)
	_title.text = Chronicle.loc(_locale, "UI_CHRONICLE_TITLE")
	_refresh_collapse_button()
	if not _content.visible:
		return
	if _world != null and _world.has_method("get_neighbours"):
		NeighbourText.observe(SimReads.read(_world, "get_neighbours"))
	_refresh_filters()
	_refresh_year()
	var info: Dictionary = SimReads.read(_world, "get_world_info") if _world != null and _world.has_method("get_world_info") else {}
	var person: int = _selected_person()
	var filtered: Array[Dictionary] = []
	var feed_rows: Array[Dictionary] = _growth_entries if _filter == GROWTH_FILTER else _entries
	for index: int in range(feed_rows.size() - 1, -1, -1):
		var row: Dictionary = feed_rows[index]
		if not passes_filtered(row, _filter, person if _person_only else -1):
			continue
		filtered.append(row)
	var ticks_per_day: int = maxi(1, int(info.get("ticks_per_day", 1440)))
	var grouped: Array = _group_entries(filtered, ticks_per_day)
	var lines: Array[String] = []
	_groups.clear()
	for item: Variant in grouped:
		if item is Dictionary and bool((item as Dictionary).get("_group", false)):
			var g: Dictionary = item as Dictionary
			var entries: Array = g["entries"]
			# The oldest native index stays stable as newer matching entries arrive.
			var group_id: String = str(int((entries.back() as Dictionary).get("index", -1)))
			_groups[group_id] = g
			var expanded: bool = bool(_expanded_groups.get(group_id, false))
			var count_text: String = _loc_trf(str(_grouping_rules.get("count_format_key", "CHRON_GROUP_COUNT_FMT")), {"count": entries.size()})
			var action_text: String = Chronicle.loc(_locale, "CHRON_GROUP_COLLAPSE" if expanded else "CHRON_GROUP_EXPAND")
			lines.append("[url=group:%s]%s · %s[/url]" % [group_id, count_text, action_text])
			if expanded:
				for entry: Dictionary in entries:
					lines.append(_event_line(entry, info))
			else:
				lines.append(_event_line(entries[0], info))
		elif item is Dictionary and (item as Dictionary).has("_presentation_text"):
			lines.append(_event_icon(-1) + str((item as Dictionary)["_presentation_text"]))
		else:
			var line: String = _event_line(item as Dictionary, info)
			if not line.is_empty():
				lines.append(line)
	for group_id: String in _expanded_groups.keys():
		if not _groups.has(group_id):
			_expanded_groups.erase(group_id)
	if not _highlighted_group_id.is_empty():
		if _groups.has(_highlighted_group_id) and bool(_expanded_groups.get(_highlighted_group_id, false)):
			var subjects: PackedInt64Array = _groups[_highlighted_group_id].get("subjects", PackedInt64Array())
			if subjects != _highlighted_subjects:
				var group_id: String = _highlighted_group_id
				_highlight_subjects(subjects)
				_highlighted_group_id = group_id
		else:
			_clear_highlights()
	_body.text = "\n\n".join(lines)
	_fit_body_lines.call_deferred()


func _event_line(row: Dictionary, info: Dictionary) -> String:
	var line: String = Chronicle.line(row, -1, _locale, info, true, true)
	return "" if line.is_empty() else _event_icon(int(row["kind"])) + line


func _event_icon(kind: int) -> String:
	var role: String = "generic"
	if kind in [0, 2, 3, 4, 10]:
		role = "family"
	elif kind in [25, 26, 44, 66]:
		role = "discovery"
	elif kind in [24, 57, 58, 67, 68, 69, 72]:
		role = "material"
	elif kind in GROWTH_KINDS:
		role = "house"
	var icon: AtlasTexture = Icons.texture(role) as AtlasTexture
	if icon == null:
		return ""
	var region: Rect2 = icon.region
	return "[img width=20 height=20 region=%d,%d,%d,%d]%s[/img]  " % [
		region.position.x, region.position.y, region.size.x, region.size.y, icon.atlas.resource_path]


func _set_collapsed(collapsed: bool) -> void:
	_content.visible = not collapsed
	_panel.size = Vector2(CARD_SIZE.x, _panel.get_combined_minimum_size().y) if collapsed else CARD_SIZE
	size = _panel.size
	if collapsed:
		_clear_highlights()
	_refresh()


func _refresh_collapse_button() -> void:
	var collapsed: bool = not _content.visible
	_collapse_button.icon = Icons.texture("chevron" if collapsed else "up-chevron")
	_collapse_button.tooltip_text = Chronicle.loc(_locale, "UI1_CHRONICLE_EXPAND" if collapsed else "UI1_CHRONICLE_COLLAPSE")
	_collapse_button.accessibility_name = _collapse_button.tooltip_text


## M5: the filter controls' texts (rebuilt on a language change).
func _refresh_filters() -> void:
	if _filter_box.item_count != FILTER_KEYS.size() or str(_filter_box.get_meta("language", "")) != _language:
		_filter_box.clear()
		for i: int in FILTER_KEYS.size():
			_filter_box.add_item(Chronicle.loc(_locale, FILTER_KEYS[i]), i)
		_filter_box.set_meta("language", _language)
	_filter_box.select(_filter if _filter != GROWTH_FILTER else 0)
	_growth_button.text = Chronicle.loc(_locale, "UI1_CHRONICLE_GROWTH")
	_growth_button.tooltip_text = Chronicle.loc(_locale, "UI1_TIP_CHRONICLE_GROWTH")
	_growth_button.set_pressed_no_signal(_filter == GROWTH_FILTER)
	_person_button.text = Chronicle.loc(_locale, "M5_FILTER_PERSON")
	_person_button.set_pressed_no_signal(_person_only)
	# M-LOOP §2.5: notable/all toggle label.
	if _notable_button != null:
		_notable_button.text = Chronicle.loc(_locale, "LOOP_CHRON_NOTABLE" if not _show_all else "LOOP_CHRON_ALL")
		_notable_button.set_pressed_no_signal(not _show_all)

## M-LOOP §2.5: toggle between notable-only and all kinds.
func _toggle_notable(notable_on: bool) -> void:
	_show_all = not notable_on
	_refresh()


func _toggle_growth(on: bool) -> void:
	set_filter(GROWTH_FILTER if on else 0)


## M5: whether `row` shows under kind group `group` (0 all; 5 삶 = no other group) and, when `person` ≥ 0, names them.
## M-LOOP §2.5: `notable_kinds` filters the default view when non-empty.
func passes_filtered(row: Dictionary, group: int, person: int) -> bool:
	# M-LOOP §2.5: when not showing all and notable_kinds is defined, filter to notable only.
	if group != GROWTH_FILTER and not _show_all and not _notable_kinds.is_empty():
		var kind: int = int(row.get("kind", -1))
		if kind not in _notable_kinds:
			return false
	return passes(row, group, person)


static func passes(row: Dictionary, group: int, person: int) -> bool:
	var kind: int = int(row.get("kind", -1))
	if group == GROWTH_FILTER and kind not in GROWTH_KINDS:
		return false
	if group > 0 and group < FILTER_KINDS.size():
		var kinds: Array = FILTER_KINDS[group]
		if group == FILTER_KINDS.size() - 1:
			for g: int in range(1, FILTER_KINDS.size() - 1):
				if (FILTER_KINDS[g] as Array).has(kind):
					return false
		elif not kinds.has(kind):
			return false
	if person >= 0:
		return int(row.get("subject", -1)) == person or int(row.get("other", -1)) == person or int(row.get("third", -1)) == person
	return true

## Select a kind group, including the independent growth filter.
func set_filter(group: int) -> void:
	_filter = clampi(group, 0, GROWTH_FILTER)
	_refresh()

## M5: show only the inspector's person (also used by tools).
func set_person_only(on: bool) -> void:
	_person_only = on
	_refresh()

## M5: the inspector's selected AgentId (alive or a record), or -1.
func _selected_person() -> int:
	var inspector: Node = get_node_or_null("../AgentInspectorPanel")
	if inspector == null or not (inspector as Control).visible:
		return -1
	return int(inspector.get("_selected_person"))

## M5: the header line for the last complete year (read again when the year changes).
func _refresh_year() -> void:
	if _world == null or not _world.has_method("get_year_summary"):
		_year_label.hide()
		return
	var info: Dictionary = SimReads.read(_world, "get_world_info")
	var per_year: int = maxi(1, int(info.get("ticks_per_year", 0)))
	@warning_ignore("integer_division")
	var last: int = maxi(_tick, 0) / per_year - 1
	var key: int = hash([last, _language])
	if key == _year_key:
		return
	_year_key = key
	_year_shown = -1
	_year_label.hide()
	if last < 0 or int(info.get("ticks_per_year", 0)) <= 0:
		return
	var read: Variant = _world.call("get_year_summary", last)
	var summary: Dictionary = read if read is Dictionary else {}
	if not bool(summary.get("complete", false)):
		return
	_year_shown = last
	_year_label.text = StoryText.year_line(_locale, summary)
	_year_label.show()

## M5: the year the header sums up (-1 none) and its text (for tests).
func year_summary() -> Dictionary:
	return {"year": _year_shown, "text": _year_label.text if _year_label.visible else ""}

## The feed's text without BBCode (for tests).
func plain_text() -> String:
	return _body.get_parsed_text()

func _fit_body_lines() -> void:
	if _body_padding == null:
		return
	var line_height: float = ceilf(_body.get_theme_font("normal_font").get_height(_body.get_theme_font_size("normal_font_size")))
	if _body.get_line_count() > 0:
		line_height = maxf(line_height, _body.get_line_height(0))
	var available: float = maxf(0.0, _body.size.y - _body_padding.content_margin_top - line_height)
	# Keep the scroll viewport on whole text lines at both ends of the feed.
	_body_padding.content_margin_bottom = line_height + fmod(available, line_height)

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_C:
		toggle_visible()
		get_viewport().set_input_as_handled()

func toggle_visible() -> void:
	visible = not visible
	if visible:
		var causal: Control = get_node_or_null("../CausalPanel") as Control
		if causal != null:
			causal.hide()
		_refresh()

func _follow_link(meta: Variant) -> void:
	var text: String = str(meta)
	if text.begins_with("group:"):
		var group_id: String = text.substr(6)
		if not _groups.has(group_id):
			return
		var expanded: bool = not bool(_expanded_groups.get(group_id, false))
		_expanded_groups[group_id] = expanded
		if expanded:
			_highlight_subjects((_groups[group_id] as Dictionary).get("subjects", PackedInt64Array()))
			_highlighted_group_id = group_id
		elif _highlighted_group_id == group_id:
			_clear_highlights()
		_refresh()
		return
	if text.begins_with("why:"):
		open_why(int(text.split(":")[1]))
		return
	var inspector: Node = get_node_or_null("../AgentInspectorPanel")
	if inspector != null:
		inspector.call("_follow_link", meta)

## M5: open the "→ 왜?" chain of chronicle entry `index` (the link's action; also used by tools and the inspector).
func open_why(index: int) -> bool:
	var why: Node = get_node_or_null("../WhyPanel")
	return why != null and bool(why.call("open", index))

func _reset() -> void:
	_next = 0
	_total = 0
	_tick = -1
	_entries.clear()
	_growth_entries.clear()
	_groups.clear()
	_expanded_groups.clear()
	_pending_porter = {}
	_unknown_kinds = 0
	_year_key = -2
	_clear_highlights()
	_refresh()
	hide()


## M-READ: group consecutive entries with the same kind and cause within one in-game day.
## Returns an array of items: each is either a single entry dict or a group dict (with `_group: true`).
func _group_entries(entries: Array[Dictionary], ticks_per_day: int) -> Array:
	var groupable: Dictionary = _grouping_rules.get("groupable_kinds", {})
	var min_count: int = int(_grouping_rules.get("min_consecutive", 2))
	if groupable.is_empty():
		var result: Array = []
		result.assign(entries)
		return result
	var result: Array = []
	var i: int = 0
	while i < entries.size():
		var entry: Dictionary = entries[i]
		var kind: int = int(entry.get("kind", -1))
		var cause: int = int(entry.get("cause", -1))
		var tick: int = int(entry.get("tick", 0))
		@warning_ignore("integer_division")
		var day: int = tick / maxi(1, ticks_per_day)
		if not groupable.has(str(kind)):
			result.append(entry)
			i += 1
			continue
		# Collect consecutive entries with same kind and cause in the same day.
		var group: Array[Dictionary] = [entry]
		var j: int = i + 1
		while j < entries.size():
			var next: Dictionary = entries[j]
			var next_kind: int = int(next.get("kind", -1))
			var next_cause: int = int(next.get("cause", -1))
			var next_tick: int = int(next.get("tick", 0))
			@warning_ignore("integer_division")
			var next_day: int = next_tick / maxi(1, ticks_per_day)
			if next_kind != kind or next_cause != cause or next_day != day:
				break
			group.append(next)
			j += 1
		if group.size() >= min_count:
			var subjects: PackedInt64Array = PackedInt64Array()
			for g_entry: Dictionary in group:
				var subject: int = int(g_entry.get("subject", -1))
				if subject >= 0 and not subjects.has(subject):
					subjects.append(subject)
			result.append({"_group": true, "entries": group, "count": group.size(),
				"kind": kind, "cause": cause, "subjects": subjects})
			i = j
		else:
			for g_entry: Dictionary in group:
				result.append(g_entry)
			i = j
	return result


func _loc_trf(key: String, params: Dictionary) -> String:
	if _locale != null and _locale.has_method("trf"):
		var result: String = str(_locale.call("trf", key, params))
		return KoreanText.words(result) if result != key else Chronicle.loc(_locale, key)
	return key


## M-READ: highlight group subjects on the map (people ringed) until closed.
func _highlight_subjects(subjects: PackedInt64Array) -> void:
	_clear_highlights()
	_highlighted_subjects = subjects
	var people: Node = get_node_or_null("/root/Main/PeopleView")
	if people != null:
		people.call("set_highlights", subjects)


## M-READ: clear subject highlights.
func _clear_highlights() -> void:
	_highlighted_group_id = ""
	if _highlighted_subjects.is_empty():
		return
	var people: Node = get_node_or_null("/root/Main/PeopleView")
	if people != null:
		people.call("clear_highlights")
	_highlighted_subjects = PackedInt64Array()


## The grouping rules dict (for tests).
func grouping_rules() -> Dictionary:
	return _grouping_rules
