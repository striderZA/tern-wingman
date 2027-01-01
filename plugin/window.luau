-- The window half: what only a window can do. It opens and focuses and closes the tabs the board asks for (a link
-- `wingman://layout?…` from the host half, answered with the new pane), opens the board, and tells the host what it hears of
-- the agents (agent_state, agent_finished) and which pane has the focus.
local focused = nil
-- A report page is opened at its file address with this query: Tern lists the block's address with it, so a report block
-- is found by its address even when it lost its saved id. The blocks this window opened are also saved in tern.kv (their
-- id and their report folder), so a block that navigated within its report is still found after a restart.
local REPORT_MARK = "wingman-report=1"
local REPORTS_KEY = "reports"

local function dec(s)
	return (string.gsub(s, "%%(%x%x)", function(h)
		return string.char(tonumber(h, 16))
	end))
end

local function tell(cx, data)
	cx.hosts:send(nil, data):next(function() end)
end

-- The repo sidebar: a window mount of the bundle `side` (sidebar.luau) in Tern's sidebar slot. The window half owns what the
-- sidebar shows and where its cursor is: the rows (from the host half's data, asked for on each beat with the rev it has),
-- which repos are folded, and the cursor. The bundle draws that model and forwards each click and key back as an event, so
-- an action never runs inside the bundle's update. A row's pane is focused and nothing else: the sidebar never opens, moves,
-- renames or closes a session, tab or worktree.
local SIDEBAR = "wingman-sidebar"
local sidebar_mounted = false
local sidebar_rev = nil
-- The repos as the host half last sent them, and the repos the user folded (by name), both kept while the window is open.
local sidebar_repos = {}
local folded = {}
-- The row the keys and commands move, by its row id: "r:<repo>", "t:<task id>" or "a:<task id>:<worker|reviewer>".
local cursor = nil
-- The task the last attention jump went to: the next jump goes on from it.
local attention_last = nil

-- The rows as they show now, top to bottom: a folded repo shows no task or agent.
local function row_list()
	local out = {}
	local function add(r)
		out[#out + 1] = r
	end
	for _, repo in ipairs(sidebar_repos) do
		add({ id = "r:" .. repo.repo, kind = "repo", repo = repo.repo })
		if not folded[repo.repo] then
			for _, t in ipairs(repo.tasks) do
				add({ id = "t:" .. t.id, kind = "task", repo = repo.repo, task = t })
				if t.worker then
					add({ id = "a:" .. t.id .. ":worker", kind = "agent", role = "worker", repo = repo.repo, task = t, agent = t.worker })
				end
				if t.reviewer then
					add({ id = "a:" .. t.id .. ":reviewer", kind = "agent", role = "reviewer", repo = repo.repo, task = t, agent = t.reviewer })
				end
			end
		end
	end
	return out
end

local function index_of(rows, id)
	for i, r in ipairs(rows) do
		if r.id == id then
			return i
		end
	end
	return nil
end

-- The rows as the bundle draws them: its words, the pane that is open, and the omp state as its own indicator.
local function model_rows(rows)
	local out = {}
	for _, r in ipairs(rows) do
		local m = { id = r.id, kind = r.kind }
		if r.kind == "repo" then
			m.text = (folded[r.repo] and "▸ " or "▾ ") .. (r.repo ~= "" and r.repo or "(no repo)")
		elseif r.kind == "task" then
			m.title = r.task.title
			m.wingman = r.task.wingman
		else
			m.role = r.role
			m.pane = r.agent.pane ~= nil
			m.omp = r.agent.omp or "none"
			m.words = r.agent.omp and ("omp " .. r.agent.omp) or "omp: no live state"
		end
		out[#out + 1] = m
	end
	return out
end

-- Sends the sidebar its model. Nothing is sent before it is mounted, and the cursor always names a row that shows.
local function push()
	if not sidebar_mounted then
		return
	end
	local rows = row_list()
	if not index_of(rows, cursor) then
		cursor = rows[1] and rows[1].id or nil
	end
	tern.ui.update(SIDEBAR, { rows = model_rows(rows), cursor = cursor, empty = #rows == 0 })
end

-- Focuses a pane on the next turn of the loop (a command's own focus is handed back to the pane when it closes, after it).
-- A pane that is not open, or that Tern no longer has, says so in a toast: a click or key on a row never does nothing.
local function focus_pane(pane)
	local n = tonumber(pane)
	tern.timer(0, function(cx)
		if not n then
			cx:toast("info", "Its agent's tab is not open yet")
		elseif not cx.session:resolve(n) then
			cx:toast("info", "Its agent's tab is closed")
		else
			cx.layout:focus(n)
		end
	end)
end

-- The tasks that need you, the most urgent first (the board's Wingman state, then a waiting agent: the `attention` number
-- the projection gives), in the sidebar's order on a tie. Each entry names its repo too.
local function attention_order()
	local list, order = {}, 0
	for _, repo in ipairs(sidebar_repos) do
		for _, t in ipairs(repo.tasks) do
			order = order + 1
			if (t.attention or 0) > 0 then
				list[#list + 1] = { task = t, repo = repo.repo, order = order }
			end
		end
	end
	table.sort(list, function(a, b)
		if a.task.attention ~= b.task.attention then
			return a.task.attention > b.task.attention
		end
		return a.order < b.order
	end)
	return list
end

-- The next task that needs you after the one the last jump went to (the first when none did, or it no longer needs you).
local function next_attention()
	local list = attention_order()
	if #list == 0 then
		return nil
	end
	local at = 0
	for i, e in ipairs(list) do
		if e.task.id == attention_last then
			at = i
		end
	end
	local pick = list[at % #list + 1]
	attention_last = pick.task.id
	return pick
end

-- One action on the sidebar: a click on a row (`click`, with its id), a key (next, prev, left, right, fold, open, attention),
-- or a command, which is the same action. `focus` makes the attention jump focus the task's pane (the command does; the key
-- only moves the cursor). Then the model is sent again.
local function act(action, id, focus)
	local rows = row_list()
	local i = index_of(rows, cursor) or 1
	local here = rows[i]
	if action == "focused" then
		-- The row that has the keyboard focus is the cursor, so the keys that follow act on it (no fold, no open).
		if index_of(rows, id) then
			cursor = id
		end
	elseif action == "click" then
		local r = rows[index_of(rows, id) or 0]
		if r then
			cursor = r.id
			if r.kind == "repo" then
				folded[r.repo] = not folded[r.repo] or nil
			elseif r.kind == "agent" then
				focus_pane(r.agent.pane)
			else
				focus_pane(r.task.focus)
			end
		end
	elseif action == "next" then
		if rows[i + 1] then
			cursor = rows[i + 1].id
		end
	elseif action == "prev" then
		if rows[i - 1] then
			cursor = rows[i - 1].id
		end
	elseif action == "attention" then
		local pick = next_attention()
		if not pick then
			tern.timer(0, function(cx)
				cx:toast("info", "Nothing needs you")
			end)
		else
			folded[pick.repo] = nil
			cursor = "t:" .. pick.task.id
			if focus then
				focus_pane(pick.task.focus)
			end
		end
	elseif here then
		if action == "left" then
			if here.kind == "repo" then
				folded[here.repo] = true
			else
				cursor = "r:" .. here.repo
			end
		elseif action == "right" then
			if here.kind == "repo" then
				folded[here.repo] = nil
			end
		elseif action == "fold" then
			folded[here.repo] = not folded[here.repo] or nil
			cursor = "r:" .. here.repo
		elseif action == "open" then
			if here.kind == "repo" then
				folded[here.repo] = not folded[here.repo] or nil
			elseif here.kind == "agent" then
				focus_pane(here.agent.pane)
			else
				focus_pane(here.task.focus)
			end
		end
	end
	push()
end

-- The bundle forwards its clicks as `row` with the row's id, the focus landing on a row as `focused` with its id, and its keys
-- as `key` with the action's name.
local function sidebar_event(ev)
	if ev.ev == "row" then
		act("click", ev.value)
	elseif ev.ev == "focused" then
		act("focused", ev.value)
	elseif ev.ev == "key" then
		act(ev.value)
	end
end

local function ensure_sidebar()
	if sidebar_mounted then
		return
	end
	sidebar_mounted = true
	tern.ui.mount(SIDEBAR, {
		ui = "side",
		slot = "sidebar.panel",
		model = { rows = {}, empty = true },
		event = sidebar_event,
		-- A mount that closes (its bundle failed, or the slot went away) is mounted again by the next beat, and the reason is logged.
		closed = function(reason)
			tern.log.warn("wingman: the sidebar closed", tostring(reason))
			sidebar_mounted = false
		end,
	})
end

-- Tern's sidebar slot is the side-tab column: it is hidden with top tabs (`tabs` not "Vertical") and while Tern's Show/hide
-- sidebar has it tucked away (`tabs_autohide`). A sidebar command is a request to see the column, so bring it up before acting
-- and the cursor move, fold or focus is on screen. Tern's commands set these preferences at once; a failure says so and the
-- action still runs on the rows.
local function show_sidebar(cx)
	ensure_sidebar()
	local ok, err = pcall(function()
		if tostring(cx.settings:get("tabs") or ""):lower() ~= "vertical" then
			cx:command("tabs:vertical")
		end
		if cx.settings:get("tabs_autohide") == true then
			cx:command("toggle_sidebar")
		end
	end)
	if not ok then
		cx:toast("warning", "Could not show the Wingman sidebar", tostring(err))
	end
end

-- Finds a block pane already in the window by its block kind (`PaneInfo.block`), so a repeat open focuses it instead of
-- adding another, and it survives a restart or a plugin reload (no duplicates).
local function find_block(cx, kind)
	for _, p in ipairs(cx.session:panes()) do
		if p.block == kind then
			return p.pane
		end
	end
	return nil
end

-- The workspace and agent panel: a standalone native block (`wingman.panel`, drawn by the host half from the same data as the
-- sidebar). A repeat open focuses the panel pane that is already in the window. Nothing here depends on the sidebar being
-- shown, and the tab orientation is never changed.
local PANEL_KIND = "wingman.panel"

local function show_panel(cx)
	local existing = find_block(cx, PANEL_KIND)
	if existing then
		tern.timer(0, function(c)
			c.layout:focus(existing)
		end)
		return true
	end
	local pane = cx:new_block(PANEL_KIND, {}, nil, { focus = true })
	if not pane then
		cx:toast("error", "Could not open the Wingman panel: the Wingman plugin's panel block is not available. Reload the plugin (Settings › Plugins) and try again.")
		return false
	end
	return true
end

local function pull_sidebar(cx)
	cx.hosts:send(nil, { op = "sidebar", rev = sidebar_rev }):next(function(res, err)
		if err or type(res) ~= "table" or res.rev == nil or res.rev == sidebar_rev then
			return
		end
		sidebar_rev = res.rev
		sidebar_repos = res.data.repos or {}
		push()
	end)
end

-- Beats while the window is open, so the host knows one is there to lay out tabs (and answers no_window when none is).
-- A timer callback gets a fresh cx; a cx is valid only during the call that received it, so none is kept for later.
local function beat(cx)
	tern.timer(2000, beat)
	tell(cx, { op = "signal", name = "window", data = {} })
	ensure_sidebar()
	pull_sidebar(cx)
end
-- The beat starts from window_start, and from a timer after load for a reload (a reload does not run window_start again for
-- a plugin that already ran it). The timer starts the beat only when window_start has not, so there is one chain at a time.
local beating = false
local function start_beat(cx)
	if beating then
		return
	end
	beating = true
	beat(cx)
end
tern.on("window_start", start_beat)
tern.timer(3000, start_beat)

tern.on("focus", function(ev, cx)
	focused = ev.pane
	-- A focus change is also a sign that the window is there: the host hears it now, not after the next beat.
	tell(cx, { op = "signal", name = "window", data = {} })
end)

tern.on("agent_state", function(ev, cx)
	tell(cx, { op = "signal", name = "agent_state", data = { pane = tostring(ev.pane), old = ev.old, new = ev.new } })
end)

tern.on("agent_finished", function(ev, cx)
	tell(cx, { op = "signal", name = "agent_finished", data = { pane = tostring(ev.pane), result = ev.result } })
end)

-- A pane this window closes is gone: the board may not restart anything in it. A pane another client closes (CLI `tern
-- close`, `tern kill session`) is not announced here; the board's reconciliation with `layout.listed` catches it.
tern.on("pane_closed", function(ev, cx)
	tell(cx, { op = "signal", name = "pane_closed", data = { pane = tostring(ev.pane) } })
end)

local function lay_out(op, p, cx)
	if op == "layout.tab" then
		local pane = cx.layout:new_tab({ cwd = p.cwd, command = p.command }, { focus = false })
		if not pane then
			error("Tern opened no tab")
		end
		if p.name and p.name ~= "" then
			local tab = cx.session:tab_of(pane)
			if tab then
				cx.layout:name_tab(tab, p.name)
			end
		end
		return pane
	elseif op == "layout.name" then
		-- The board marks an agent's tab by its task's state: the tab of the pane is renamed, and nothing else is touched.
		local tab = cx.session:tab_of(tonumber(p.pane))
		if not tab then
			error("Tern has no tab for pane " .. tostring(p.pane))
		end
		cx.layout:name_tab(tab, p.name)
		return tonumber(p.pane)
	elseif op == "layout.split" then
		local pane = cx.layout:split(tonumber(p.pane), p.dir or "right", { cwd = p.cwd }, { focus = false })
		if not pane then
			error("Tern opened no split")
		end
		return pane
	elseif op == "layout.read" then
		local text = cx.session:read(tonumber(p.pane), { as = "text", lines = p.lines, scrollback = p.scrollback })
		return tonumber(p.pane), type(text) == "string" and text or ""
	elseif op == "layout.focus" then
		cx.layout:focus(tonumber(p.pane))
		return tonumber(p.pane)
	elseif op == "layout.close" then
		cx.layout:close(tonumber(p.pane))
		return tonumber(p.pane)
	elseif op == "layout.listed" then
		-- A pane whose program exited is still a block in its tab until it is closed. `tab_of` and `panes` are the
		-- window's own session view (all the window's sessions); 0 means it is gone. Verified live on Tern
		-- 1.0.5 (WNG-75): exited blocks listed, a CLI-closed pane absent; with no window the board gets an error and stays manual.
		local want = tonumber(p.pane)
		if not want then
			return 0
		end
		if cx.session:tab_of(want) ~= nil then
			return want
		end
		for _, info in cx.session:panes() do
			if info.pane == want then
				return want
			end
		end
		return 0
	elseif op == "layout.inspect" then
		-- What the board needs before typing a launch into a pane and after it: whether the pane is listed, what runs
		-- there, whether its shell is at a prompt, and the agents Tern reports on it (their model and session file too).
		-- The fields are documented in Tern's API reference (`cx.session:pane`, `cx.agents:list`) and were verified live
		-- with Tern 1.0.5 and omp 19.8.14 (including `model`), like `layout.listed` above. A failing agents list raises,
		-- so the board treats the inspection as unknown.
		local want = tonumber(p.pane)
		if not want then
			return 0, "{}"
		end
		local info = cx.session:pane(want)
		if not info then
			for _, i in ipairs(cx.session:panes()) do
				if i.pane == want then
					info = i
					break
				end
			end
		end
		local out = { listed = info ~= nil, pane = info and tostring(want) or "", kind = "", program = "", busy = false, at_prompt = false, exited = false }
		if info then
			out.kind = info.kind or ""
			out.program = info.program or ""
			out.busy = info.busy == true
			out.at_prompt = info.at_prompt == true
			out.exited = info.exited ~= nil and info.exited ~= false
			if out.exited == false and info.state == "exited" then
				out.exited = true
			end
		end
		local agents = {}
		local list = cx.agents:list()
		for _, a in ipairs(list) do
			if tostring(a.pane) == tostring(want) then
				table.insert(agents, {
					pane = tostring(a.pane),
					command = a.command or "",
					model = a.model or "",
					state = a.state or "",
					omp_session_file = a.omp_session_file or "",
				})
			end
		end
		out.agents = tern.json.array(agents)
		return want, tern.json.encode(out)
	end
	error("unknown layout op " .. op)
end

-- A report shown in Tern: an HTML page in a browser block docked beside the board (its relative assets load from its
-- folder), anything else in a file block as a preview. Answers `show_done` with what Tern did.
-- A browser op answers `{ ok = answer }` or `{ error = {kind, message} }`. Each callback gets the fresh cx it is given: the
-- route's cx is dead by then, so it is never kept.
local function answer_of(res)
	return type(res) == "table" and res.ok or nil
end
local function failure(err, res)
	local e = err or (type(res) == "table" and res.error) or nil
	if not e then
		return nil
	end
	return type(e) == "table" and tostring(e.message or e) or tostring(e)
end
-- A block is a report of this window when it carries the mark, or when it is a block this window saved (same id) and its
-- address is still in that report's folder. The user's own blocks match neither.
local function is_report(b, saved)
	if type(b) ~= "table" or type(b.url) ~= "string" then
		return false
	end
	if string.find(b.url, REPORT_MARK, 1, true) then
		return true
	end
	for _, s in ipairs(saved) do
		if s.block == b.block and string.sub(b.url, 1, #s.folder) == s.folder then
			return true
		end
	end
	return false
end
-- Closes the report blocks in `blocks` one after another, then calls `after` with the fresh cx of the last answer.
local function close_reports(c, blocks, saved, i, after)
	if i > #blocks then
		return after(c)
	end
	local b = blocks[i]
	if not is_report(b, saved) then
		return close_reports(c, blocks, saved, i + 1, after)
	end
	c.browser:call({ op = "close", block = b.block }):next(function(_, _, c2)
		close_reports(c2, blocks, saved, i + 1, after)
	end)
end
-- The folder a report's address is in: a page navigated within it keeps this prefix.
local function folder_of(url)
	return string.match(url, "^(.*/)") or url
end
-- Opens the report beside the board (a browser block takes only beside, below or over), saves its id and folder, then
-- hands its block back, so no script keeps driving it.
local function open_page(c, p, done)
	local url = p.url .. "?" .. REPORT_MARK
	c.browser:call({ op = "open", url = url, owner = tonumber(p.pane), how = "beside", show = true }):next(function(res, err, c2)
		local why = failure(err, res)
		if why then
			return done(c2, false, why)
		end
		local block = (answer_of(res) or {}).block
		if not block then
			return done(c2, true)
		end
		tern.kv.set(REPORTS_KEY, { { block = block, folder = folder_of(p.url) } })
		c2.browser:call({ op = "release", block = block }):next(function(_, _, c3)
			done(c3, true)
		end)
	end)
end
-- Before a report is shown, the report blocks Tern lists (this window's, restored ones included) are closed, so at most
-- one docks beside the board. A Markdown report takes a tab after that.
local function show(p, cx, done)
	cx.browser:call({ op = "blocks" }):next(function(res, err, c)
		local why = failure(err, res)
		if why then
			return done(c, false, why)
		end
		local saved = tern.kv.get(REPORTS_KEY) or {}
		close_reports(c, (answer_of(res) or {}).blocks or {}, saved, 1, function(c2)
			if p.html then
				return open_page(c2, p, done)
			end
			tern.kv.set(REPORTS_KEY, nil)
			local ok, e = pcall(function()
				c2:open(p.path, "tab")
			end)
			done(c2, ok, (not ok) and tostring(e) or nil)
		end)
	end)
end

tern.route.link(function(link, cx)
	-- A panel row's click (the host half's `wingman://focus?pane=N`): the pane is focused as a sidebar row focuses it, and a pane
	-- that is not open says so in a toast.
	local focus_pane_id = string.match(link.url, "^wingman://focus%?pane=(%d+)$")
	if focus_pane_id then
		focus_pane(tonumber(focus_pane_id))
		return { handled = true }
	end
	local show_id, show_payload = string.match(link.url, "^wingman://show%?id=(%d+)&p=(.*)$")
	if show_id then
		local ok, p = pcall(tern.json.decode, dec(show_payload))
		if not ok then
			tell(cx, { op = "show_done", id = tonumber(show_id), ok = false, message = "the request was not read" })
			return { handled = true }
		end
		show(p, cx, function(answer_cx, shown, message)
			tell(answer_cx, { op = "show_done", id = tonumber(show_id), ok = shown, message = message })
		end)
		return { handled = true }
	end
	local id, op, payload = string.match(link.url, "^wingman://layout%?id=(%d+)&op=([^&]*)&p=(.*)$")
	if not id then
		return nil
	end
	local ok, result, text = pcall(function()
		return lay_out(dec(op), tern.json.decode(dec(payload)), cx)
	end)
	if ok then
		tell(cx, { op = "layout_done", id = tonumber(id), ok = true, pane = result, text = text })
	else
		tell(cx, { op = "layout_done", id = tonumber(id), ok = false, message = tostring(result) })
	end
	return { handled = true }
end)

local BOARD_KIND = "wingman.board"

-- The Wingman home on this machine: the folder the installed package's `home.txt` names, or the environment when the
-- package runs without that file (as the plugin tests do).
local function wingman_home()
	local ok, dir = pcall(tern.fs.read, "home.txt", 4096)
	if ok and type(dir) == "string" then
		dir = string.match(dir, "^%s*(.-)%s*$")
		if dir ~= "" then
			return dir
		end
	end
	local env = tern.getenv("TERN_WINGMAN_HOME")
	if env and env ~= "" then
		return env
	end
	local user = tern.getenv("HOME") or tern.getenv("USERPROFILE")
	if user and user ~= "" then
		return user .. "/.tern-wingman"
	end
	return nil
end

-- The editor for the settings file: `tern` (Tern's own file block, the default) or the command line `board.editor` names,
-- which gets the settings path appended.
local function settings_editor(path)
	local ok, text = pcall(tern.fs.read, path, 1048576)
	if not ok or type(text) ~= "string" or text == "" then
		return "tern"
	end
	local decoded, cfg = pcall(tern.json.decode, text)
	if not decoded or type(cfg) ~= "table" then
		return "tern"
	end
	local value
	if type(cfg.board) == "table" then
		value = cfg.board.editor
	end
	if value == nil then
		value = cfg["board.editor"]
	end
	if type(value) ~= "string" then
		return "tern"
	end
	local editor = string.match(value, "^%s*(.-)%s*$")
	if editor == "" or string.lower(editor) == "tern" or string.lower(editor) == "none" then
		return "tern"
	end
	return editor
end

local function quoted_path(path)
	if tern.runtime.os == "windows" then
		return '"' .. string.gsub(path, '"', "\\\"") .. '"'
	end
	return "'" .. string.gsub(path, "'", "'\\''") .. "'"
end

local function open_settings(cx)
	local home = wingman_home()
	if not home then
		cx:toast("error", "Could not find the Wingman folder")
		return
	end
	local path = home .. "/settings/config.json"
	-- Like focus_pane: the open must wait a turn, because a command's own focus is handed back to the pane when its
	-- palette closes; opening synchronously would leave the file or terminal tab in the background.
	local function open()
		tern.timer(0, function(c)
			local editor = settings_editor(path)
			if editor == "tern" then
				c:open(path, "tab")
				return
			end
			c.layout:new_tab({ command = editor .. " " .. quoted_path(path), agent = false })
		end)
	end
	local exists_ok, exists = pcall(tern.fs.exists, path)
	if exists_ok and exists then
		open()
		return
	end
	local dir = string.match(path, "^(.*)[/\\][^/\\]*$")
	if dir then
		pcall(tern.fs.mkdir, dir)
	end
	local ok, await = pcall(tern.fs.write, path, "{}\n")
	if not ok then
		cx:toast("error", "Could not create the Wingman settings file", tostring(await))
		return
	end
	await:next(function(_, err, cx2)
		if err then
			(cx2 or cx):toast("error", "Could not create the Wingman settings file", tostring(err))
		else
			open()
		end
	end)
end

tern.command({
	id = "board",
	title = "Open Wingman board",
	icon = "sparkle",
	keys = { "ctrl+alt+w" },
	run = function(cx)
		-- A board already open is focused, not duplicated (same lookup as the panel). Otherwise open one beside the pane it was
		-- asked from (the focused one): to its right, half and half, and the board takes the focus. The repo it works in is
		-- that pane's folder, which the block starts in.
		local existing = find_block(cx, BOARD_KIND)
		if existing then
			tern.timer(0, function(c)
				c.layout:focus(existing)
			end)
			return
		end
		local from = focused
		cx:new_block(BOARD_KIND, from and { "--from", tostring(from) } or {}, nil, { target = from, dir = "right", ratio = 0.5, focus = true })
	end,
})

tern.command({
	id = "approve",
	title = "Approve the task of the focused agent",
	icon = "success",
	keys = { "ctrl+alt+a" },
	run = function(cx)
		if focused then
			tell(cx, { op = "approve_pane", pane = tostring(focused) })
		else
			cx:toast("info", "Focus a task's agent first")
		end
	end,
})

-- The sidebar's commands: the keys it has, from anywhere (palette, or their chords). The cursor moves in the window half, so
-- these need no focus in the sidebar.
tern.command({
	id = "sidebar_next_row",
	title = "Next row in the Wingman sidebar",
	description = "Moves the sidebar's cursor down one row: a repo, a task, or an agent under it.",
	icon = "sparkle",
	keys = { "ctrl+alt+m" },
	run = function(cx)
		show_sidebar(cx)
		act("next")
	end,
})

tern.command({
	id = "sidebar_prev_row",
	title = "Previous row in the Wingman sidebar",
	description = "Moves the sidebar's cursor up one row.",
	icon = "sparkle",
	keys = { "ctrl+alt+h" },
	run = function(cx)
		show_sidebar(cx)
		act("prev")
	end,
})

tern.command({
	id = "sidebar_fold",
	title = "Fold or unfold the Wingman sidebar's repo",
	description = "Folds the repo the sidebar's cursor is on, or unfolds it when it is folded; on a task or agent, folds its repo.",
	icon = "sparkle",
	keys = { "ctrl+alt+o" },
	run = function(cx)
		show_sidebar(cx)
		act("fold")
	end,
})

tern.command({
	id = "sidebar_open",
	title = "Open the Wingman sidebar's row",
	description = "Focuses the pane of the row under the sidebar's cursor (an agent or a task's agent), or folds the repo it is on.",
	icon = "sparkle",
	keys = { "ctrl+alt+i" },
	run = function(cx)
		show_sidebar(cx)
		act("open")
	end,
})

tern.command({
	id = "sidebar_attention",
	title = "Go to the next task that needs you",
	description = "Moves the sidebar's cursor to the next task that needs you, the most urgent first (a failed review or a failed merge, then what waits for your yes or your answer, then a waiting agent), and focuses its agent's pane. Press again for the next one.",
	icon = "sparkle",
	keys = { "ctrl+alt+n" },
	run = function(cx)
		show_sidebar(cx)
		act("attention", nil, true)
	end,
})

-- Opens or focuses the Wingman panel from anywhere: the palette row, and the Wingman widget in the widget bar (which the user
-- places from Edit widgets), so the panel can be reached with the sidebar hidden.
tern.command({
	id = "show_panel",
	title = "Open the Wingman panel",
	description = "Opens the Wingman panel (the workspace and agent list) as its own block, or focuses it when it is already open.",
	icon = "sparkle",
	run = function(cx)
		show_panel(cx)
	end,
})

tern.chrome.widget("panel", {
	name = "Wingman panel",
	description = "Opens the Wingman panel.",
	icon = "sparkle",
	render = function(_pane)
		return { text = "Wingman", title = "Open the Wingman panel", command = "plugin.wingman.show_panel" }
	end,
})

tern.command({
	id = "settings",
	title = "Open Wingman settings",
	description = "Opens Wingman's settings file (config.json) in a text editor: Tern's built-in editor, or the command `board.editor` names.",
	icon = "gear",
	keys = { "ctrl+alt+e" },
	run = function(cx)
		open_settings(cx)
	end,
})

tern.command({
	id = "coordinator",
	title = "Go to the Wingman Coordinator",
	icon = "sparkle",
	keys = { "ctrl+alt+k" },
	run = function(cx)
		-- Its tab is started first when it is not running; Tern then moves to it.
		tell(cx, { op = "open_coordinator" })
	end,
})
