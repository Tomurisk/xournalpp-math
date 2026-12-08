function initUi()
  app.registerUi({
    menu = "Quit (Ctrl+W)",
    callback = "quitApp",
    accelerator = "<Control>w"
  })
end

function quitApp()
  app.uiAction({ action = "ACTION_QUIT" })
end
