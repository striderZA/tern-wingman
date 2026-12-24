-- The repo sidebar's view: the window half mounts it in Tern's sidebar and sends its model, the board's repos, tasks and
-- agents (window.luau). Each repo is a heading; each task its title and its Wingman status; each open agent a row that
-- focuses its pane when clicked (the click is sent to the window half, which does the focus), with its live omp state
-- beside it as its own indicator. An agent whose tab is not open yet is a plain row, and its omp state is none. The bundle
-- only draws and forwards: nothing here acts on Tern.
local kit = tern.kit

local view = nil

-- The omp state is a separate indicator, not part of the row: a row is what it focuses, the state is what Tern says.
local function agent(ui, parent, key, label, a)
	if a.pane then
		kit.el(parent, key, "div", {
			class = "wm-agent wm-open",
			text = label,
			on = { click = function() ui.send(key, "go", a.pane) end },
		})
	else
		kit.el(parent, key, "div", { class = "wm-agent", text = label .. " (tab not open yet)" })
	end
	local omp = a.omp or "none"
	local words = a.omp and ("omp " .. a.omp) or "omp: no live state"
	kit.el(parent, key .. "-omp", "div", { class = "wm-omp wm-omp-" .. omp, text = words })
end

local function render(ui, model)
	view = view or kit.view()
	view.render(ui, "", nil, function(root)
		if #model.repos == 0 then
			kit.el(root, "idle", "div", { class = "wm-idle", text = "No tasks yet." })
			return
		end
		for _, repo in ipairs(model.repos) do
			local r = kit.el(root, "repo:" .. repo.repo, "div", { class = "wm-repo" })
			kit.el(r, "name", "div", { class = "wm-repo-name", text = repo.repo ~= "" and repo.repo or "(no repo)" })
			for _, t in ipairs(repo.tasks) do
				local node = kit.el(r, "task:" .. t.id, "div", { class = "wm-task" })
				kit.el(node, "title", "div", { class = "wm-task-title", text = t.title })
				kit.el(node, "wingman", "div", {
					class = "wm-wingman wm-st-" .. t.wingman.key,
					text = "Wingman: " .. t.wingman.text,
				})
				if t.worker then
					agent(ui, node, "worker", "worker", t.worker)
				end
				if t.reviewer then
					agent(ui, node, "reviewer", "reviewer", t.reviewer)
				end
			end
		end
	end)
end

return {
	mount = function(ui, model)
		render(ui, model)
	end,
	update = function(ui, model)
		render(ui, model)
	end,
	event = function(ui, ev)
		if view then
			view.event(ui, ev)
		end
	end,
}
