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

-- Apps in boxes match the console's dark look. Only this session's environment changes (Console+
-- passes it to the apps it starts), never the account's settings; an account that already
-- prefers dark keeps its own theme.
local function prefers_dark()
    local query = io.popen("gsettings get org.gnome.desktop.interface color-scheme 2>/dev/null")
    if not query then return false end
    local scheme = query:read("*a") or ""
    query:close()
    return scheme:find("prefer%-dark") ~= nil
end
if not prefers_dark() then
    hl.env("ADW_DEBUG_COLOR_SCHEME", "prefer-dark")
    if not os.getenv("GTK_THEME") then hl.env("GTK_THEME", "Adwaita:dark") end
    -- Desktop mode drops this look again for the account's own desktop apps.
    hl.env("CONSOLEPLUS_SET_DARK", "1")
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
    -- Saved logins for apps. SDDM's PAM usually starts the keyring already; this covers
    -- setups where it doesn't, and does nothing when it's running.
    hl.exec_cmd("sh -c 'command -v gnome-keyring-daemon >/dev/null && exec gnome-keyring-daemon --start --components=secrets'")
    hl.exec_cmd("/usr/share/consoleplus/supervise")
end)

hl.bind("SUPER + P", hl.dsp.exec_cmd(run_consoleplus), { description = "Focus Console+" })

hl.bind("CTRL + ALT + Escape", hl.dsp.exit(), { description = "Return to startup chooser" })

-- Desktop mode (Power > Desktop Mode in Console+): the account's own Hyprland config on top of
-- this one, with its startup apps held back for Console+ to start and later stop. Console+
-- creates the marker and reloads; returning removes it and reloads again.
if runtime then
    local marker = io.open(runtime .. "/consoleplus/desktop-mode", "r")
    if marker then
        marker:close()
        local desktop = loadfile(config .. "/consoleplus/desktop-mode.lua")
        if desktop then
            local ok, err = pcall(desktop)
            if not ok then print("consoleplus: desktop-mode.lua: " .. tostring(err)) end
        end
    end
end
