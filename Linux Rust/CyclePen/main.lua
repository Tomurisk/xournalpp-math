local PEN_SIZES = {
  "ACTION_SIZE_FINE",
  "ACTION_SIZE_MEDIUM",
  "ACTION_SIZE_THICK"
}
local penSizeIdx = 1

function cyclePenSize()
  penSizeIdx = (penSizeIdx % #PEN_SIZES) + 1
  app.uiAction({["action"] = PEN_SIZES[penSizeIdx]})
end

function initUi()
  app.registerUi({
    ["menu"] = "Cycle pen size",
    ["callback"] = "cyclePenSize",
    ["accelerator"] = "<Alt>s"
  })
end
