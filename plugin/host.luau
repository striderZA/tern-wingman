-- The host half: runs on the daemon, so the board keeps working with no window open. It spawns `tern-wingman serve` and
-- speaks the JSON-lines wire to it (core/tern/wire.rs, protocol 2): the board block shows the view serve sends and passes
-- keys and events back; serve's pane requests are answered here (pane.list, pane.write, clipboard.copy) or by the window half
-- (layout.*, show.file: a report shown in Tern's own viewer).
-- Nothing of the board's logic is here.
local PROTOCOL = 2
local VERSION = "0.3.0"

local child = nil
local unloading = false
local views = {} -- pane -> what serve last sent for that board block: { view, title, status }
local blocks = {} -- pane -> BlockCx of a running board block
local opens = {} -- pane -> the `open` message serve was told of it, told again whenever a new serve starts
local fx = nil -- an EffectCx of a window half that spoke lately, kept to ask it to lay out tabs; nil when none is there
local lapse = nil -- the timer that forgets it: a window half beats every 2 s, so 6 s of silence is a closed window
local window = "" -- the key of the window that last spoke
local waiting = {} -- serve's request id -> true while a window works on it
-- The repo sidebar's data as serve last sent it. The window half asks for it on its beat and is answered with the data only
-- when the rev it has is not this one. The rev carries a value unique to this host's run, so a host restarted at 0 again is
-- not mistaken for an unchanged one.
local EMPTY = { repos = {} }
local sidebar_epoch = tostring({})
local sidebar_seq = 0
local sidebar = { rev = sidebar_epoch .. "/0", data = EMPTY }
local function set_sidebar(data)
	sidebar_seq = sidebar_seq + 1
	sidebar = { rev = sidebar_epoch .. "/" .. sidebar_seq, data = data }
end

local function send(msg)
	if child then
		pcall(function()
			child:write(tern.json.encode(msg) .. "\n")
		end)
	end
end

local function answer(id, ok, result, code, message)
	if ok then
		send({ t = "res", id = id, ok = true, result = result or {} })
	else
		send({ t = "res", id = id, ok = false, error = { code = code or "plugin_error", message = message or "failed" } })
	end
end

local function enc(s)
	return (string.gsub(s, "[^%w%-%._~]", function(c)
		return string.format("%%%02X", string.byte(c))
	end))
end

local sizes = {}
local function note_size(pane, cols, rows)
	if not cols or not rows then
		return
	end
	local last = sizes[pane]
	if last and last[1] == cols and last[2] == rows then
		return
	end
	sizes[pane] = { cols, rows }
	send({ t = "resize", pane = tostring(pane), cols = cols, rows = rows })
end

local function render_one(pane, cx)
	local v = views[pane]
	pcall(function()
		cx:render()
		if v and v.status then
			cx:status(v.status.state, { msg = v.status.msg, kind = v.status.kind })
		else
			cx:status(nil)
		end
	end)
end

local function render_all()
	for pane, cx in blocks do
		render_one(pane, cx)
	end
end

-- A request of serve's. The pane ops are answered here; a layout op is a link the window half takes.
local function request(id, op, p)
	if op == "pane.list" then
		local out = {}
		for _, pane in tern.pane.list() do
			table.insert(out, { pane = tostring(pane.pane), cwd = pane.cwd, program = pane.program, title = pane.title, busy = pane.busy })
		end
		answer(id, true, { panes = tern.json.array(out) })
	elseif op == "pane.write" then
		local pane = tonumber(p.pane)
		if not pane then
			return answer(id, false, nil, "bad_pane", "no pane number")
		end
		tern.pane.write(pane, p.text or "")
		if p.submit then
			-- A program takes text and its enter in one write as a paste, whose enter is a new line: the enter comes after.
			tern.timer(300, function()
				tern.pane.write(pane, "\r")
				answer(id, true, {})
			end)
		else
			answer(id, true, {})
		end
	elseif op == "block.exit" then
		-- The board closes its own pane: a block that says it is blocked asks before its pane closes, so it says nothing first.
		local cx = blocks[tonumber(p.pane)]
		if not cx then
			tern.log.warn("wingman: block.exit for a pane with no board block", tostring(p.pane))
			return answer(id, false, nil, "no_block", "no such board block")
		end
		pcall(function()
			cx:status(nil)
		end)
		answer(id, true, {})
		cx:exit(0)
	elseif op == "clipboard.copy" then
		-- The board's copy when it must know it worked (a report whose page could not open): answered, not logged only.
		local cx = blocks[tonumber(p.pane)]
		if not cx then
			return answer(id, false, nil, "no_block", "no such board block")
		end
		local ok2, err = pcall(function()
			cx:copy(p.text or "")
		end)
		if ok2 then
			answer(id, true, {})
		else
			answer(id, false, nil, "copy_failed", tostring(err))
		end
	elseif op == "show.file" then
		-- Tern's own viewer shows a report: the window half opens it (a browser block or a file block) and answers.
		if not fx then
			return answer(id, false, nil, "no_window", "no window has spoken to this plugin yet")
		end
		waiting[id] = true
		fx:open("wingman://show?id=" .. id .. "&p=" .. enc(tern.json.encode(p)), { window = window })
	elseif string.sub(op, 1, 7) == "layout." then
		if not fx then
			return answer(id, false, nil, "no_window", "no window has spoken to this plugin yet")
		end
		waiting[id] = true
		fx:open("wingman://layout?id=" .. id .. "&op=" .. enc(op) .. "&p=" .. enc(tern.json.encode(p)), { window = window })
	else
		answer(id, false, nil, "unknown_op", "the plugin does not do " .. op)
	end
end

local function heard(cx)
	fx = cx
	if lapse then
		lapse:cancel()
	end
	lapse = tern.timer(6000, function()
		fx = nil
		lapse = nil
	end)
end

local function on_line(line)
	local ok, msg = pcall(tern.json.decode, line)
	if not ok or type(msg) ~= "table" then
		return tern.log.warn("wingman: a line that is not JSON", line)
	end
	if msg.t == "hello" then
		if msg.protocol ~= PROTOCOL then
			tern.log.warn("wingman: serve speaks protocol " .. tostring(msg.protocol) .. ", this plugin " .. PROTOCOL)
		end
	elseif msg.t == "refuse" then
		tern.log.warn("wingman: serve refused: " .. tostring(msg.reason))
	elseif msg.t == "sidebar" then
		set_sidebar(msg.data or EMPTY)
	elseif msg.t == "view" then
		local pane = tonumber(msg.pane)
		views[pane or 0] = { view = msg.view, title = msg.title, status = msg.status }
		local cx = pane and blocks[pane]
		if cx then
			render_one(pane, cx)
		end
	elseif msg.t == "copy" then
		local cx = blocks[tonumber(msg.pane)]
		if cx then
			local ok2, err = pcall(function()
				cx:copy(msg.text or "")
			end)
			if not ok2 then
				tern.log.warn("wingman: the clipboard did not take the text: " .. tostring(err))
				cx:toast("error", "Could not copy the report link", tostring(err))
			end
		end
	elseif msg.t == "bell" then
		local cx = blocks[tonumber(msg.pane)]
		if cx then
			pcall(function()
				cx:toast("info", msg.text or "A task needs you")
			end)
		end
	elseif msg.t == "req" then
		local ok2, err = pcall(request, msg.id, msg.op, msg.params or {})
		if not ok2 then
			answer(msg.id, false, nil, "plugin_error", tostring(err))
		end
	end
end

local function ensure_child()
	if child or unloading then
		return
	end
	local bin = tern.fs.read("binary.txt", 4096)
	child = tern.process.spawn({ bin, "serve" }, {
		stdout = on_line,
		stderr = function(line)
			tern.log.debug("wingman serve", line)
		end,
		exit = function(r)
			child = nil
			waiting = {}
			set_sidebar(EMPTY) -- no serve, no data
			tern.log.warn("wingman: serve ended with " .. tostring(r.status))
			if r.status == 2 or r.status == 3 then
				local down = { state = "error", msg = "Wingman is not running: " .. (r.status == 2 and "plugin and binary disagree on the protocol" or "another Tern Wingman serve has this home"), kind = "error" }
				for pane, _ in blocks do
					views[pane] = { view = nil, title = nil, status = down }
				end
				render_all()
			elseif not unloading then
				tern.timer(3000, ensure_child)
			end
		end,
	})
	send({ t = "hello", protocol = PROTOCOL, plugin = VERSION })
	-- A serve that starts after the blocks did (it was restarted, or the plugin reloaded) is told what each block is.
	for _, msg in opens do
		send(msg)
	end
end

-- The folder of a pane: the repo the board works in is the folder of the pane it was opened beside.
local function pane_cwd(id)
	if id == nil or id == "" then
		return nil
	end
	for _, pane in tern.pane.list() do
		if tostring(pane.pane) == tostring(id) then
			return pane.cwd
		end
	end
	return nil
end

tern.block.define("board", {
	font = "sans",
	init = function(cx, args, saved)
		blocks[cx.pane] = cx
		ensure_child()
		-- The pane the board was opened beside (the window half's `--from <pane>` argument; a restored block keeps it).
		local from = saved and saved.from or ""
		if args then
			for i, a in args do
				if a == "--from" and args[i + 1] then
					from = args[i + 1]
				end
			end
		end
		opens[cx.pane] = { t = "open", window = window, cwd = pane_cwd(from) or cx.cwd or "", cols = cx.cols, rows = cx.rows, pane = tostring(cx.pane), from = from }
		send(opens[cx.pane])
		return { pane = cx.pane, from = from }
	end,
	view = function(state, cx)
		-- The pane's size is read here too: a window that is dragged to another size re-renders the block, and the board lays
		-- itself out for the width it has (a card beside the list or under it).
		note_size(state.pane, cx and cx.cols, cx and cx.rows)
		local v = views[state.pane]
		return v and v.view or { main = tern.ui.col({ tern.ui.text("Starting Wingman…") }) }
	end,
	title = function(state)
		local v = views[state.pane]
		return v and v.title or "Wingman"
	end,
	key = function(state, key, _cx)
		send({ t = "key", key = key, window = window, pane = tostring(state.pane) })
		return false -- the view that comes back renders
	end,
	-- The block's width is what the draft wraps at: serve is told whenever it changes.
	resize = function(state, cols, rows, _cx)
		note_size(state.pane, cols, rows)
	end,
	event = function(state, ev, cx)
		if ev.window then
			window = ev.window
		end
		if ev.ev == "focus" then
			cx:frame({ { "focus", ev.id } })
		end
		send({ t = "event", ev = ev, window = window, pane = tostring(state.pane) })
	end,
	unmount = function(state, _cx)
		blocks[state.pane] = nil
		opens[state.pane] = nil
		views[state.pane] = nil
		sizes[state.pane] = nil
		send({ t = "close", pane = tostring(state.pane) })
	end,
	save = function(state)
		return { v = 1, from = state and state.from or "" }
	end,
})

-- The window half's reports and asks, and the answers to the layout links.
tern.on("message", function(ev, cx)
	heard(cx)
	if ev.window then
		window = ev.window
	end
	local d = ev.data
	if d.op == "sidebar" then
		if d.rev == sidebar.rev then
			return { rev = sidebar.rev }
		end
		return sidebar
	end
	if d.op == "layout_done" then
		if waiting[d.id] then
			waiting[d.id] = nil
			if d.ok then
				answer(d.id, true, { pane = tostring(d.pane), text = d.text })
			else
				answer(d.id, false, nil, "layout_failed", d.message)
			end
		end
	elseif d.op == "show_done" then
		if waiting[d.id] then
			waiting[d.id] = nil
			if d.ok then
				answer(d.id, true, {})
			else
				answer(d.id, false, nil, "show_failed", d.message)
			end
		end
	elseif d.op == "signal" then
		send({ t = "signal", name = d.name, data = d.data })
	elseif d.op == "open_coordinator" then
		send({ t = "message", data = d })
	elseif d.op == "approve_pane" then
		send({ t = "message", data = d })
	end
	return true
end)

tern.on("pane_exited", function(ev, _cx)
	send({ t = "signal", name = "pane_exited", data = { pane = tostring(ev.pane), status = ev.status } })
end)


-- A task's tab runs its agent's program and arguments as the board wrote them (`omp --session-id …`), so Tern knows the pane
-- for omp and runs the same line again after a restart (omp opens the session its `--session-id` names). What the task's own environment is, Tern is told as the tab spawns: the board
-- keeps the launch of each session in <home>/data/launch/<session>.json, and the session is found on the line.
local home_dir = nil
local function home()
	if home_dir == nil then
		local ok, dir = pcall(tern.fs.read, "home.txt", 4096)
		home_dir = ok and dir or false
	end
	return home_dir
end
local function read_launch(file)
	local ok, text = pcall(tern.fs.read, file, 65536)
	if not ok then
		return nil
	end
	local ok2, launch = pcall(tern.json.decode, text)
	return ok2 and type(launch) == "table" and launch or nil
end
local function launch_env(session)
	local dir = home()
	if not dir then
		return nil
	end
	local launch = read_launch(dir .. "/data/launch/" .. session .. ".json")
	return launch and launch.env or nil
end
-- The launch a pane runs: the record the board wrote when it opened the pane's tab (pane.<n>.json), then the launch it names.
local function launch_of_pane(pane)
	local dir = home()
	local record = dir and pane and read_launch(dir .. "/data/launch/pane." .. tostring(pane) .. ".json")
	return record and record.name and read_launch(dir .. "/data/launch/" .. record.name .. ".json") or nil
end
local UUID = "%x+%-%x+%-%x+%-%x+%-%x+"
-- The session a line names: `--session-id <uuid>`, `--resume <uuid>` or `--resume '<dir>/<time>_<uuid>.jsonl'`.
local function session_of(line)
	return string.match(line, "%-%-session%-id%s+['\"]?(" .. UUID .. ")")
		or string.match(line, "%-%-resume%s+['\"]?(" .. UUID .. ")")
		or string.match(line, "_(" .. UUID .. ")%.jsonl")
end
-- A folder as the board and Tern write it: separators, a trailing one and case (Windows) do not make it another folder.
local function same_folder(a, b)
	if type(a) ~= "string" or type(b) ~= "string" then
		return false
	end
	local function norm(p)
		return string.lower(string.gsub(string.gsub(p, "\\", "/"), "/+$", ""))
	end
	return norm(a) == norm(b)
end
-- Puts `--session <id>` after OpenCode's program word on a line: the program itself, or the command a shell runs (`-c 'opencode …'`).
local function with_session(args, session)
	for i, a in ipairs(args) do
		local s, e = string.find(a, "opencode ", 1, true)
		while s do
			if s == 1 or string.match(string.sub(a, s - 1, s - 1), "[%s;&|(\"']") then
				args[i] = string.sub(a, 1, e) .. "--session " .. session .. " " .. string.sub(a, e + 1)
				return true
			end
			s, e = string.find(a, "opencode ", e + 1, true)
		end
	end
	return false
end
tern.on("spawn", function(spec)
	-- An OpenCode pane the board opened: its launch is found by the pane. OpenCode names its session only once it has learned
	-- one, so a restarted pane gets that session on its line. The launch's environment is set as for omp.
	local launch = launch_of_pane(spec.env.TERN_PANE)
	if launch and launch.program == "opencode" then
		if not same_folder(launch.cwd, spec.cwd) then
			return nil
		end
		for k, v in pairs(launch.env or {}) do
			spec.env[k] = v
		end
		if launch.session and launch.session ~= "" and not string.find(table.concat(spec.args, " "), "--session", 1, true) then
			if string.match(spec.program, "opencode$") or string.match(spec.program, "opencode%.exe$") then
				local args = { "--session", launch.session }
				for _, a in ipairs(spec.args) do
					table.insert(args, a)
				end
				spec.args = args
			else
				with_session(spec.args, launch.session)
			end
		end
		return spec
	end
	local line = table.concat(spec.args, " ")
	if not string.find(line, "omp ", 1, true) then
		return nil
	end
	local session = session_of(line)
	local env = session and launch_env(session)
	if not env then
		return nil
	end
	for k, v in env do
		spec.env[k] = v
	end
	return spec
end)

-- When Tern holds an omp session handle for a restored pane it runs the pane's own command and adds `--resume <file>`
-- (daemon/server/persist.rs); omp refuses `--session-id` together with it, so the board's own panes (the ones it keeps a launch
-- for) lose `--session-id` and a doubled `--resume` is cut to the last. With no handle Tern replays the line as it was and
-- this filter is not called (seen in every restart of the proof). Any other omp pane of the user's Tern comes back as it was.
tern.on("reopen", function(ev)
	local session = ev.agent == "omp" and session_of(ev.command)
	if not (session and launch_env(session)) then
		return nil
	end
	local line = string.gsub(ev.command, "%s%-%-session%-id%s+%S+", "")
	local first, count, pos = nil, 0, 1
	while true do
		local a, b = string.find(line, "%s%-%-resume%s+", pos)
		if not a then
			break
		end
		local quote = string.sub(line, b + 1, b + 1)
		local e
		if quote == "'" or quote == '"' then
			e = select(2, string.find(line, quote .. "[^" .. quote .. "]*" .. quote, b + 1))
		else
			e = select(2, string.find(line, "%S+", b + 1))
		end
		e = e or b
		count = count + 1
		if count == 1 then
			first = { a, e }
		end
		pos = e + 1
	end
	if count > 1 then
		line = string.sub(line, 1, first[1] - 1) .. string.sub(line, first[2] + 1)
	end
	tern.log.warn("wingman: reopen", ev.command, "->", line)
	return line
end)

tern.on("unload", function(_cx)
	unloading = true
	if child then
		child:close_stdin() -- serve ends on the end of its input
	end
end)

ensure_child()
