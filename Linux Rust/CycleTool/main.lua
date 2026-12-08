local PEN_SIZES = {
  "fine",
  "medium",
  "thick"
}

local colorList = {
  {"black", 0x000000},
  {"lightblue", 0x00c0ff},
  {"red", 0xff0000},
  {"lightgreen", 0x00ff00}
}

function initUi()
  app.registerUi({
    ["menu"] = "Cycle pen size",
    ["callback"] = "cyclePenSize",
    ["accelerator"] = "<Alt>s"
  })
  app.registerUi({
    ["menu"] = "Cycle through color list",
    ["callback"] = "cycle",
    ["accelerator"] = "<Alt>c"
  })
end

function cyclePenSize()
  local toolInfo = app.getToolInfo("active")
  local currentSize = ""

  if toolInfo and toolInfo.size then
    if type(toolInfo.size) == "table" then
      currentSize = toolInfo.size.name or ""
    else
      currentSize = tostring(toolInfo.size)
    end
  end

  currentSize = string.lower(currentSize)
  if currentSize == "thin" then
    currentSize = "fine"
  end

  local nextIdx = 1
  for i, sizeName in ipairs(PEN_SIZES) do
    if string.lower(sizeName) == currentSize then
      nextIdx = (i % #PEN_SIZES) + 1
      break
    end
  end

  local actions = {
    fine = "ACTION_SIZE_FINE",
    medium = "ACTION_SIZE_MEDIUM",
    thick = "ACTION_SIZE_THICK"
  }
  app.uiAction({["action"] = actions[PEN_SIZES[nextIdx]] or "ACTION_SIZE_FINE"})
end

function cycle()
  local toolInfo = app.getToolInfo("active")
  local currentColor = toolInfo and toolInfo.color or -1
  local nextIdx = 1

  for i, item in ipairs(colorList) do
    if item[2] == currentColor then
      nextIdx = (i % #colorList) + 1
      break
    end
  end

  app.changeToolColor({["color"] = colorList[nextIdx][2], ["selection"] = true})
end

