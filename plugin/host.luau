-- The host half: runs on the daemon, so the board keeps working with no window open. It spawns `tern-wingman serve` and
-- speaks the JSON-lines wire to it (core/tern/wire.rs, protocol 2): the board block shows the view serve sends and passes
-- keys and events back; serve's pane requests are answered here (pane.list, pane.write, clipboard.copy) or by the window half
-- (layout.*, show.file: a report shown in Tern's own viewer).
-- Nothing of the board's logic is here.
local PROTOCOL = 2
local VERSION = "0.3.3"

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
-- The panel blocks (the native workspace and agent panel, `wingman.panel`) running now: pane -> BlockCx. They draw the same
-- sidebar data, so a change re-renders them.
local panels = {}
local function set_sidebar(data)
	sidebar_seq = sidebar_seq + 1
	sidebar = { rev = sidebar_epoch .. "/" .. sidebar_seq, data = data }
	for pane, cx in panels do
		pcall(function()
			cx:render()
		end)
	end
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
	elseif op == "pane.host_list" then
		-- Only the pane numbers this host has a running program in (an exited block is left out): presence can be
		-- confirmed here with no window, absence cannot be called a closed tab.
		local out = {}
		for _, pane in tern.pane.list() do
			table.insert(out, tostring(pane.pane))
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

-- The workspace and agent panel: a standalone native block (`wingman.panel`) that lists the same repos, tasks and agents as the
-- sidebar, from the data serve sent. A row's click sends `wingman://focus?pane=<pane>` to the window that clicked, whose route
-- handler focuses the pane (and toasts when it is not open). Nothing on it depends on the sidebar being shown.
local function panel_rows()
	local rows = {}
	local function row(text, pane)
		rows[#rows + 1] = tern.ui.button(text, { variant = "quiet", role = "wingman-row", actions = { click = "focus:" .. (pane or "") } })
	end
	local repos = sidebar.data.repos or {}
	if #repos == 0 then
		rows[#rows + 1] = tern.ui.text("No tasks yet.")
		return rows
	end
	for _, repo in ipairs(repos) do
		rows[#rows + 1] = tern.ui.text(repo.repo ~= "" and repo.repo or "(no repo)")
		for _, t in ipairs(repo.tasks or {}) do
			local wingman = type(t.wingman) == "table" and t.wingman.text or "?"
			row((t.title or "(untitled)") .. " · Wingman: " .. wingman, t.focus)
			if type(t.worker) == "table" then
				row("  worker · omp " .. (t.worker.omp or "none"), t.worker.pane)
			end
			if type(t.reviewer) == "table" then
				row("  reviewer · omp " .. (t.reviewer.omp or "none"), t.reviewer.pane)
			end
		end
	end
	return rows
end

tern.block.define("panel", {
	font = "sans",
	init = function(cx, _args, _saved)
		panels[cx.pane] = cx
		return { pane = cx.pane }
	end,
	view = function(_state, _cx)
		return { main = tern.ui.col(panel_rows()) }
	end,
	title = function(_state)
		return "Wingman"
	end,
	event = function(_state, ev, cx)
		if ev.ev ~= "action" or type(ev.act) ~= "string" then
			return
		end
		local pane = ev.act:match("^focus:(%d*)$")
		if not pane then
			return
		end
		if pane == "" then
			cx:toast("info", "Its agent's tab is not open yet")
		else
			cx:open("wingman://focus?pane=" .. pane)
		end
	end,
	unmount = function(state, _cx)
		panels[state.pane] = nil
	end,
	save = function(state)
		return { v = 1 }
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
local function launch_of(session)
	if home_dir == nil then
		local ok, dir = pcall(tern.fs.read, "home.txt", 4096)
		home_dir = ok and dir or false
	end
	if not home_dir then
		return nil
	end
	local ok, text = pcall(tern.fs.read, home_dir .. "/data/launch/" .. session .. ".json", 65536)
	if not ok then
		return nil
	end
	local ok2, launch = pcall(tern.json.decode, text)
	return ok2 and type(launch) == "table" and launch or nil
end
local function launch_env(session)
	local launch = launch_of(session)
	return launch and launch.env or nil
end
-- omp options that take a value: their value is not a prompt and is kept with them.
local OMP_VALUE = {
	["--model"] = true, ["--smol"] = true, ["--slow"] = true, ["--plan"] = true, ["--preset"] = true,
	["--prewalk-into"] = true, ["--plan-yolo-into"] = true, ["--provider"] = true, ["--api-key"] = true,
	["--provider-session-id"] = true, ["--prompt-cache-key"] = true, ["--system-prompt"] = true,
	["--system-prompt-template"] = true, ["--append-system-prompt"] = true, ["--agent-name"] = true,
	["--profile"] = true, ["--alias"] = true, ["--cwd"] = true, ["--mode"] = true, ["--config"] = true,
	["--add-dir"] = true, ["--resume"] = true, ["--session"] = true, ["--restore"] = true, ["--fork"] = true,
	["--session-dir"] = true, ["--session-id"] = true, ["--models"] = true, ["--tools"] = true,
	["--thinking"] = true, ["--service-tier"] = true, ["--hook"] = true, ["-e"] = true, ["--extension"] = true,
	["--trusted-extension"] = true, ["--plugin-dir"] = true, ["--skills"] = true, ["--skill"] = true,
	["--only-mcp"] = true, ["--export"] = true, ["--spinner-interval"] = true, ["--max-fps"] = true,
	["--motion"] = true, ["--prepaint"] = true, ["--max-time"] = true, ["--output-schema"] = true,
	["--output-schema-mode"] = true, ["--warn-cost"] = true, ["--max-cost"] = true, ["--approval-mode"] = true,
}
-- A restored board pane is rebuilt from its launch, interactive and with no prompt or print mode. Session flags are
-- left out because Tern appends `--resume`/`--restore` after the command (WNG-64 P4).
local function launch_args(args)
	local out = {}
	if type(args) ~= "table" then
		return out
	end
	local i = 1
	while i <= #args do
		local a = tostring(args[i])
		local name = string.match(a, "^([^=]+)=") or a
		local inline = string.find(a, "=", 1, true) ~= nil
		if a == "--" then
			break
		elseif a == "-p" or (string.sub(a, 1, 2) == "-p" and string.sub(a, 1, 2) ~= "--") or name == "--print" then
			i = i + 1
		elseif name == "--goal" then
			if inline then i = i + 1 else i = i + 2 end
		elseif name == "--resume" or name == "--session-id" or name == "--restore" or name == "--fork" or name == "--session" or name == "-r" then
			if inline then i = i + 1 else i = i + 2 end
		elseif OMP_VALUE[name] then
			table.insert(out, a)
			if not inline and args[i + 1] ~= nil then
				table.insert(out, tostring(args[i + 1]))
			end
			if inline then i = i + 1 else i = i + 2 end
		elseif string.sub(a, 1, 1) == "-" and #a > 1 then
			table.insert(out, a)
			i = i + 1
		else
			i = i + 1 -- a positional prompt is never restored
		end
	end
	return out
end
local function is_pwsh(shell)
	local s = string.lower(tostring(shell or ""))
	return string.find(s, "pwsh", 1, true) ~= nil or string.find(s, "powershell", 1, true) ~= nil
end
local function plain_word(w, pwsh)
	if w == "" then
		return false
	end
	for i = 1, #w do
		local c = string.sub(w, i, i)
		if not (string.match(c, "[%w_@%%+=:,./-]") or (pwsh and c == "\\")) then
			return false
		end
	end
	return true
end
local function quote_word(w, pwsh)
	if plain_word(w, pwsh) then
		return w
	end
	if pwsh then
		return "'" .. string.gsub(w, "'", "''") .. "'"
	end
	return "'" .. string.gsub(w, "'", "'\\''") .. "'"
end
local function launch_command(launch, shell)
	local pwsh = is_pwsh(shell)
	local program = tostring(launch.program or "omp")
	local words = { quote_word(program, pwsh) }
	for _, a in ipairs(launch_args(launch.args)) do
		table.insert(words, quote_word(tostring(a), pwsh))
	end
	local line = table.concat(words, " ")
	if pwsh and not plain_word(program, pwsh) then
		line = "& " .. line
	end
	return line
end
-- Splits a command line into words for the prompt check/rewrite: quotes group and are unquoted here; a backslash
-- escapes on POSIX shells and is a literal path character on PowerShell.
local function split_command(line, pwsh)
	local out = {}
	local cur = ""
	local has = false
	local quote = nil
	local i = 1
	local n = #line
	while i <= n do
		local c = string.sub(line, i, i)
		if quote == "'" then
			if c == "'" then
				if pwsh and string.sub(line, i + 1, i + 1) == "'" then
					cur = cur .. "'"
					has = true
					i = i + 1
				else
					quote = nil
				end
			else
				cur = cur .. c
				has = true
			end
		elseif quote == '"' then
			if c == '"' then
				quote = nil
			elseif (pwsh and c == "`") or (not pwsh and c == "\\") then
				local nx = string.sub(line, i + 1, i + 1)
				if nx ~= "" then
					cur = cur .. nx
					has = true
					i = i + 1
				end
			else
				cur = cur .. c
				has = true
			end
		elseif c == "'" or c == '"' then
			quote = c
			has = true
		elseif not pwsh and c == "\\" then
			local nx = string.sub(line, i + 1, i + 1)
			if nx ~= "" then
				cur = cur .. nx
				has = true
				i = i + 1
			end
		elseif string.match(c, "%s") then
			if has then
				table.insert(out, cur)
				cur = ""
				has = false
			end
		else
			cur = cur .. c
			has = true
		end
		i = i + 1
	end
	if has then
		table.insert(out, cur)
	end
	return out
end
local function is_omp_word(w)
	local name = string.match(w, "[^/\\]+$") or w
	return string.lower(string.gsub(name, "%.exe$", "")) == "omp"
end
-- Drops print mode and positional prompts from an omp command line, keeping every other flag (the session, Tern's
-- own system prompt, the board's hook). The board's launch never carries a prompt; a restored pane from before P4 does.
local function strip_prompt_command(line, pwsh)
	local words = split_command(line, pwsh)
	local at = nil
	for i, w in ipairs(words) do
		if is_omp_word(w) then
			at = i
			break
		end
	end
	if not at then
		return line
	end
	local out = {}
	for i = 1, at do
		table.insert(out, words[i])
	end
	local changed = false
	local i = at + 1
	while i <= #words do
		local a = words[i]
		local name = string.match(a, "^([^=]+)=") or a
		local inline = string.find(a, "=", 1, true) ~= nil
		if a == "--" then
			changed = true
			break
		elseif a == "-p" or (string.sub(a, 1, 2) == "-p" and string.sub(a, 1, 2) ~= "--") or name == "--print" then
			changed = true
			i = i + 1
		elseif name == "--goal" then
			changed = true
			if inline then i = i + 1 else i = i + 2 end
		elseif OMP_VALUE[name] then
			table.insert(out, a)
			if not inline and words[i + 1] ~= nil then
				table.insert(out, words[i + 1])
				i = i + 1
			end
			i = i + 1
		elseif string.sub(a, 1, 1) == "-" and #a > 1 then
			table.insert(out, a)
			i = i + 1
		else
			changed = true
			i = i + 1 -- a positional prompt is never restored
		end
	end
	if not changed then
		return line
	end
	local parts = {}
	for _, w in ipairs(out) do
		if w == "&" then
			table.insert(parts, w)
		else
			table.insert(parts, quote_word(w, pwsh))
		end
	end
	return table.concat(parts, " ")
end
local UUID = "%x+%-%x+%-%x+%-%x+%-%x+"
-- The session a line names: `--session-id <uuid>`, `--resume <uuid>` or `--resume '<dir>/<time>_<uuid>.jsonl'`.
local function session_of(line)
	return string.match(line, "%-%-session%-id%s+['\"]?(" .. UUID .. ")")
		or string.match(line, "%-%-resume%s+['\"]?(" .. UUID .. ")")
		or string.match(line, "_(" .. UUID .. ")%.jsonl")
end
tern.on("spawn", function(spec)
	local line = table.concat(spec.args, " ")
	if not string.find(line, "omp ", 1, true) and line ~= "omp" then
		return nil
	end
	local session = session_of(line)
	local launch = session and launch_of(session)
	if not launch then
		return nil
	end
	local changed = false
	if type(spec.args) == "table" then
		local pwsh = is_pwsh(spec.program)
		for i, a in ipairs(spec.args) do
			local text = tostring(a)
			if string.find(text, "omp ", 1, true) or text == "omp" then
				local safe = strip_prompt_command(text, pwsh)
				if safe ~= text then
					spec.args[i] = safe
					changed = true
					tern.log.warn("wingman: stripped a prompt from a restored launch", text, "->", safe)
				end
			end
		end
	end
	if type(launch.env) == "table" then
		for k, v in launch.env do
			spec.env[k] = v
		end
	elseif not changed then
		return nil
	end
	return spec
end)

-- When Tern holds an omp session handle for a restored pane it runs the pane's own command and adds `--resume <file>`
-- (daemon/server/persist.rs); omp refuses `--session-id` together with it, so the board's own panes (the ones it keeps a launch
-- for) are rebuilt from the launch with its session flags left out and Tern's flag appended. A pane Tern restores without a
-- handle (a plain command block, such as a legacy print-mode run) replays its saved line; the spawn filter above strips a
-- prompt or print mode from that line before it runs (WNG-64 P4). Any other omp pane of the user's Tern comes back as it was.
tern.on("reopen", function(ev)
	if ev.agent ~= "omp" then
		return nil
	end
	local session = session_of(ev.command) or session_of(ev.session or "") or string.match(ev.session or "", "^(" .. UUID .. ")$")
	local launch = session and launch_of(session)
	if not (launch and type(launch.program) == "string" and launch.program ~= "") then
		return nil
	end
	local line = launch_command(launch, ev.shell)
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
