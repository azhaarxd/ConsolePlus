-- Hyprland 0.55+ Lua configuration.
hl.window_rule({
    name = "consoleplus",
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
    no_follow_mouse = true,
    focus_on_activate = true,
    opacity = "1 override 1 override 1 override",
    -- fullscreen = true, -- Enable to enforce fullscreen on map.
})

hl.on("hyprland.start", function ()
    hl.exec_cmd("consoleplus --background")
end)

hl.unbind("SUPER + P")
hl.bind("SUPER + P", hl.dsp.exec_cmd("consoleplus --toggle"),
    { description = "Toggle Console+" })
