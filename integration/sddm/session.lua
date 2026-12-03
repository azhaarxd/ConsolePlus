-- Dedicated compositor session started by SDDM after the Linux account signs in.
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = 1 })

-- Console+ writes these rules atomically in this compositor's private runtime directory.
-- An unlisted output uses the preferred-mode rule above.
local runtime = os.getenv("XDG_RUNTIME_DIR")
local signature = os.getenv("HYPRLAND_INSTANCE_SIGNATURE")
if runtime and signature then
    local path = runtime .. "/hypr/" .. signature .. "/consoleplus-displays"
    local rules = loadfile(path .. "-preview.lua") or loadfile(path .. ".lua")
    if rules then rules() end
end

hl.config({
    general = { gaps_in = 0, gaps_out = 0, border_size = 0 },
    decoration = { rounding = 0 },
    misc = { disable_hyprland_logo = true, disable_splash_rendering = true, background_color = 0x080b14 },
})

-- Keyboard, mouse and touchpad from Settings in Console+. It writes this file; nothing else does.
local config = os.getenv("XDG_CONFIG_HOME") or ((os.getenv("HOME") or "") .. "/.config")
local input = loadfile(config .. "/consoleplus/session-input.lua")
if input then
    local ok, err = pcall(input)
    if not ok then print("consoleplus: session-input.lua: " .. tostring(err)) end
end

hl.env("CONSOLEPLUS_LOGIN_MODE", "console")
hl.env("XDG_CURRENT_DESKTOP", "ConsolePlus:Hyprland")

hl.window_rule({
    name = "consoleplus-shell",
    match = { class = "^consoleplus$" },
    float = true,
    move = { 0, 0 },
    size = { "(monitor_w)", "(monitor_h)" },
    border_size = 0,
    rounding = 0,
    decorate = false,
    no_anim = true,
    no_blur = true,
    no_shadow = true,
    no_dim = true,
    focus_on_activate = true,
    opacity = "1 override 1 override 1 override",
})

local run_consoleplus = "/usr/bin/consoleplus"

hl.on("hyprland.start", function ()
    hl.exec_cmd("dbus-update-activation-environment --systemd WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP HYPRLAND_INSTANCE_SIGNATURE")
    hl.exec_cmd("hypridle -c /usr/share/consoleplus/idle.conf")
    hl.exec_cmd("/usr/share/consoleplus/supervise")
end)

hl.bind("SUPER + P", hl.dsp.exec_cmd(run_consoleplus), { description = "Focus Console+" })
hl.bind("CTRL + ALT + Escape", hl.dsp.exit(), { description = "Return to startup chooser" })
