-- ==========================================
-- SETTINGS (change these values as needed)
-- ==========================================
local TARGET_ZOOM = 100 -- Desired zoom level in percent (e.g., 100, 120, 150)
local DELAY_MS = 300    -- Startup delay in milliseconds
local WACOM_DEVICE = "Wacom Intuos BT M Pen stylus"
local WACOM_AREA = "1053x921+507+107" -- Format: WidthxHeight+OffsetX+OffsetY
local WACOM_DEFAULT = "desktop"
-- ==========================================

-- sudo dnf install lua-lgi
local has_lgi, lgi = pcall(require, "lgi")
local wacomMappedToArea = false

local function setWacomOutput(target)
  os.execute(string.format('xsetwacom --set "%s" MapToOutput %s', WACOM_DEVICE, target))
end

function toggleWacomArea()
  if wacomMappedToArea then
    setWacomOutput(WACOM_DEFAULT)
    wacomMappedToArea = false
  else
    setWacomOutput(WACOM_AREA)
    wacomMappedToArea = true
  end
end

function applyZoom()
  -- 1. Reset to an exact 100% baseline first
  app.uiAction({["action"] = "ACTION_ZOOM_100"})

  -- 2. If target is not 100%, adjust in 10% steps
  if TARGET_ZOOM ~= 100 then
    local steps = math.floor((TARGET_ZOOM - 100) / 10 + 0.5)
    if steps > 0 then
      for i = 1, steps do
        app.uiAction({["action"] = "ACTION_ZOOM_IN"})
      end
    elseif steps < 0 then
      for i = 1, math.abs(steps) do
        app.uiAction({["action"] = "ACTION_ZOOM_OUT"})
      end
    end
  end

  return false -- stops the timer
end

function initUi()
  local home = os.getenv("HOME")
  os.execute("nohup " .. home .. "/.local/bin/xournalpp-math >/dev/null 2>&1 &")

  setWacomOutput(WACOM_AREA)
  wacomMappedToArea = true

  if has_lgi then
    lgi.GLib.timeout_add(lgi.GLib.PRIORITY_DEFAULT, DELAY_MS, applyZoom)
  end

  app.registerUi({
    ["menu"] = "Set Zoom to " .. TARGET_ZOOM .. "%",
    ["callback"] = "applyZoom",
    ["accelerator"] = "<Alt>1"
  })

  app.registerUi({
    ["menu"] = "Toggle Wacom Area",
    ["callback"] = "toggleWacomArea",
    ["accelerator"] = "<Control><Shift>n"
  })
end
