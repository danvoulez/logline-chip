-- Hammerspoon: hold-to-talk (F18)
--
-- 1) Install Hammerspoon
-- 2) Put this file into ~/.hammerspoon/init.lua (or require it)
-- 3) Make sure `dan` is in PATH

local key = "F18"

local function sh(cmd)
  hs.task.new("/bin/bash", nil, {"-lc", cmd}):start()
end

hs.hotkey.bind({}, key, function()
  sh("dan rec-start")
end, function()
  sh("dan rec-stop")
end)
