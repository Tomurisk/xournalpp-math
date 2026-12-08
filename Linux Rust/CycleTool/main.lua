local PEN_SIZES = {
  "ACTION_SIZE_FINE",
  "ACTION_SIZE_MEDIUM",
  "ACTION_SIZE_THICK"
}
local penSizeIdx = 1

local colorList = {
  {"black", 0x000000},
  {"lightblue", 0x00c0ff},
  {"red", 0xff0000},
  {"lightgreen", 0x00ff00}
}
local currentColor = 0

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
  penSizeIdx = (penSizeIdx % #PEN_SIZES) + 1
  app.uiAction({["action"] = PEN_SIZES[penSizeIdx]})
end

function cycle()
  if (currentColor < #colorList) then
    currentColor = currentColor + 1
  else
    currentColor = 1
  end
  app.changeToolColor({["color"] = colorList[currentColor][2], ["selection"] = true})
end
