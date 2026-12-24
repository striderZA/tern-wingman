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

-- The repo sidebar: a window mount of the bundle `side` (sidebar.luau) in Tern's sidebar slot. Its data is the host half's,
-- asked for on each beat with the rev it has (the host answers with the data only when that rev moved). A click on a row
-- focuses its pane and nothing else: the sidebar never opens, moves, renames or closes a session, tab or worktree.
local SIDEBAR = "wingman-sidebar"
local sidebar_mounted = false
local sidebar_rev = nil

-- The bundle forwards a row's click as the event `go` with the row's pane number as its value.
local function sidebar_event(ev)
	local pane = ev.ev == "go" and tonumber(ev.value)
	if pane then
		tern.timer(0, function(cx)
			cx.layout:focus(pane)
		end)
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
		model = { repos = {} },
		event = sidebar_event,
		-- A mount that closes (its bundle failed, or the slot went away) is mounted again by the next beat, and the reason is logged.
		closed = function(reason)
			tern.log.warn("wingman: the sidebar closed", tostring(reason))
			sidebar_mounted = false
		end,
	})
end

local function pull_sidebar(cx)
	cx.hosts:send(nil, { op = "sidebar", rev = sidebar_rev }):next(function(res, err)
		if err or type(res) ~= "table" or res.rev == nil or res.rev == sidebar_rev then
			return
		end
		sidebar_rev = res.rev
		tern.ui.update(SIDEBAR, res.data)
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

tern.command({
	id = "board",
	title = "Open Wingman board",
	icon = "sparkle",
	keys = { "ctrl+alt+w" },
	run = function(cx)
		-- Beside the pane it was asked from (the focused one): to its right, half and half, and the board takes the focus. The
		-- repo it works in is that pane's folder, which the block starts in.
		local from = focused
		cx:new_block("wingman.board", from and { "--from", tostring(from) } or {}, nil, { target = from, dir = "right", ratio = 0.5, focus = true })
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
