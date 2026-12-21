-- The host half: runs on the daemon, so the board keeps working with no window open. It spawns `tern-wingman serve` and
-- speaks the JSON-lines wire to it (core/tern/wire.rs, protocol 1): the board block shows the view serve sends and passes
-- keys and events back; serve's pane requests are answered here (pane.list, pane.write) or by the window half (layout.*).
-- Nothing of the board's logic is here.
local PROTOCOL = 1
local VERSION = "0.1.0"

local child = nil
local unloading = false
local view = nil -- the last view serve sent, decoded
local title = "Wingman"
local status = nil
local blocks = {} -- pane -> BlockCx of a running board block
local fx = nil -- an EffectCx of a window half that spoke lately, kept to ask it to lay out tabs; nil when none is there
local lapse = nil -- the timer that forgets it: a window half beats every 2 s, so 6 s of silence is a closed window
local window = "" -- the key of the window that last spoke
local waiting = {} -- serve's request id -> true while a window works on it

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

local function render_all()
	for pane, cx in blocks do
		pcall(function()
			cx:render()
			if status then
				cx:status(status.state, { msg = status.msg, kind = status.kind })
			else
				cx:status(nil)
			end
		end)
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
	elseif msg.t == "view" then
		view = msg.view
		title = msg.title or title
		status = msg.status
		render_all()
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
			tern.log.warn("wingman: serve ended with " .. tostring(r.status))
			if r.status == 2 or r.status == 3 then
				status = { state = "error", msg = "Wingman is not running: " .. (r.status == 2 and "plugin and binary disagree on the protocol" or "another Tern Wingman serve has this home"), kind = "error" }
				render_all()
			elseif not unloading then
				tern.timer(3000, ensure_child)
			end
		end,
	})
	send({ t = "hello", protocol = PROTOCOL, plugin = VERSION })
end

tern.block.define("board", {
	font = "sans",
	init = function(cx, _args, _saved)
		blocks[cx.pane] = cx
		ensure_child()
		send({ t = "open", window = window, cwd = cx.cwd or "", cols = cx.cols, rows = cx.rows })
		return { pane = cx.pane }
	end,
	view = function(_state, _cx)
		return view or { main = tern.ui.col({ tern.ui.text("Starting Wingman…") }) }
	end,
	title = function(_state)
		return title
	end,
	key = function(_state, key, _cx)
		send({ t = "key", key = key, window = window })
		return false -- the view that comes back renders
	end,
	event = function(_state, ev, cx)
		if ev.window then
			window = ev.window
		end
		if ev.ev == "focus" then
			cx:frame({ { "focus", ev.id } })
		end
		send({ t = "event", ev = ev, window = window })
	end,
	unmount = function(state, _cx)
		blocks[state.pane] = nil
	end,
	save = function(_state)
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
	if d.op == "layout_done" then
		if waiting[d.id] then
			waiting[d.id] = nil
			if d.ok then
				answer(d.id, true, { pane = tostring(d.pane), text = d.text })
			else
				answer(d.id, false, nil, "layout_failed", d.message)
			end
		end
	elseif d.op == "signal" then
		send({ t = "signal", name = d.name, data = d.data })
	elseif d.op == "approve_pane" then
		send({ t = "message", data = d })
	end
	return true
end)

tern.on("pane_exited", function(ev, _cx)
	send({ t = "signal", name = "pane_exited", data = { pane = tostring(ev.pane), status = ev.status } })
end)


-- A task's tab runs its agent's program and arguments as the board wrote them (`omp --session-id …`), so Tern knows the pane
-- for omp and runs it again after a restart. What the task's own environment is, Tern is told as the tab spawns: the board
-- keeps the launch of each session in <home>/data/launch/<session>.json, and the session is found on the line (the first
-- start has `--session-id`, a restart `--resume '<file>'` whose name ends in the same id).
local home_dir = nil
local function launch_env(session)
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
	return ok2 and type(launch) == "table" and launch.env or nil
end
local UUID = "%x+%-%x+%-%x+%-%x+%-%x+"
tern.on("spawn", function(spec)
	local line = table.concat(spec.args, " ")
	if not string.find(line, "omp ", 1, true) then
		return nil
	end
	local session = string.match(line, "%-%-session%-id%s+'?(" .. UUID .. ")") or string.match(line, "_(" .. UUID .. ")%.jsonl")
	local env = session and launch_env(session)
	if not env then
		return nil
	end
	for k, v in env do
		spec.env[k] = v
	end
	return spec
end)

-- Tern opens the session again with `--resume <file>` added to the pane's own command, and omp takes one session flag only.
tern.on("reopen", function(ev)
	-- Only a session the board launched (it keeps its launch): any other omp pane of the user's Tern comes back as it was.
	local session = ev.agent == "omp" and string.match(ev.command, "%-%-session%-id%s+(" .. UUID .. ")")
	if session and launch_env(session) then
		return (string.gsub(ev.command, "%s%-%-session%-id%s+%S+", ""))
	end
	return nil
end)

tern.on("unload", function(_cx)
	unloading = true
	if child then
		child:close_stdin() -- serve ends on the end of its input
	end
end)

ensure_child()
