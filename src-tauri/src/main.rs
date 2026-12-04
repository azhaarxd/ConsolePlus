fn main() {
    // GTK and WebKit must see these before their threads start.
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "wayland,x11");
    }
    let dmabuf = std::env::var("CONSOLEPLUS_WEBKIT_DMABUF").or_else(|_| std::env::var("PLAYDECK_WEBKIT_DMABUF"));
    if dmabuf.as_deref() == Ok("0")
        && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    // Lightweight mode (Settings > Modes) draws without GPU compositing, which saves
    // memory on older computers. Settings leaves this marker for the next start.
    if consoleplus_lib::lightweight_marker().is_some_and(|marker| marker.exists())
        && std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none()
    {
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }

    consoleplus_lib::run();
}
