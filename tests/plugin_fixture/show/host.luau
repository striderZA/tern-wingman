-- The fixture's host half: defines the `board` and `panel` blocks the manifest declares. The panel's one row clicks
-- `wingman://focus?pane=2` through `cx:open`, as the real host half does, so the navigation path is the shipped one.
-- The real host half (plugin/host.luau) also runs `tern-wingman serve`; this stub runs nothing.
tern.block.define("board", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({ tern.ui.text("Wingman fixture") }) }
	end,
})

tern.block.define("panel", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({
			tern.ui.button("Focus agent", { variant = "quiet", role = "wingman-row", actions = { click = "focus:2" } }),
		}) }
	end,
	event = function(_state, ev, cx)
		if ev.ev == "action" and ev.act == "focus:2" then
			cx:open("wingman://focus?pane=2")
		end
	end,
	title = function(_state)
		return "Wingman"
	end,
})

tern.on("message", function(ev, _cx)
	if ev.data.op == "sidebar" then
		return { rev = "fixture-show/1", data = { repos = {} } }
	end
end)
