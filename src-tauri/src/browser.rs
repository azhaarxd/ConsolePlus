//! Web apps (YouTube, Netflix, cloud gaming) run in a browser window of their own.
//!
//! Every web app gets a dedicated profile folder. That keeps its sign-in apart from the
//! user's everyday browsing, and it makes the browser start a separate process instead of
//! handing the address to a browser that is already open, so the launch stays in its own
//! unit and can be followed like any other app.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Engine {
    Chromium,
    Firefox,
}

/// How a browser gets the Widevine module that DRM video (Netflix, for example) needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Widevine {
    Missing,
    /// Ships with the browser.
    Bundled,
    /// Downloaded into the browser's everyday profile. Dedicated profiles link to it.
    Component(PathBuf),
    /// The browser fetches it itself once DRM playback is allowed (Firefox).
    OnDemand,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Browser {
    /// The Flatpak app ID, or the executable's name.
    pub id: String,
    pub name: String,
    pub engine: Engine,
    /// The words that start it, such as `["/usr/bin/chromium"]` or
    /// `["/usr/bin/flatpak", "run", "org.chromium.Chromium"]`.
    pub command: Vec<String>,
    /// Where its Console+ profiles live. A Flatpak can only write inside its own data folder.
    pub profile_root: PathBuf,
    pub widevine: Widevine,
}

impl Browser {
    pub fn plays_drm(&self) -> bool {
        self.widevine != Widevine::Missing
    }
}

pub struct WebApp<'a> {
    /// Names the profile folder and the window class.
    pub id: &'a str,
    pub url: &'a str,
    /// Fullscreen with no browser controls. Otherwise a plain app window.
    pub kiosk: bool,
    pub drm: bool,
    pub user_agent: Option<&'a str>,
}

/// The window class (Wayland app ID) a web app's window is given.
pub fn window_class(app_id: &str) -> String {
    format!("consoleplus-{app_id}")
}

pub fn profile_dir(browser: &Browser, app: &WebApp) -> PathBuf {
    browser.profile_root.join(app.id)
}

/// Picks the browser for a web app from `browsers`, which is in order of preference.
/// Chromium-family browsers come first because they have an app mode; an app that needs DRM
/// skips those without Widevine. Returns `None` only when no browser is installed.
pub fn choose(browsers: &[Browser], drm: bool) -> Option<&Browser> {
    let usable = |browser: &&Browser| !drm || browser.plays_drm();
    browsers
        .iter()
        .filter(|browser| browser.engine == Engine::Chromium)
        .find(usable)
        .or_else(|| {
            browsers
                .iter()
                .filter(|browser| browser.engine == Engine::Firefox)
                .find(usable)
        })
        .or_else(|| browsers.first())
}

/// The command line that opens `app` in `browser`.
pub fn command(browser: &Browser, app: &WebApp) -> Vec<String> {
    let profile = profile_dir(browser, app).to_string_lossy().into_owned();
    let class = window_class(app.id);
    let mut argv = browser.command.clone();
    match browser.engine {
        Engine::Chromium => {
            argv.extend([
                format!("--user-data-dir={profile}"),
                format!("--class={class}"),
                "--no-first-run".into(),
                "--no-default-browser-check".into(),
                "--ozone-platform-hint=auto".into(),
            ]);
            if let Some(agent) = app.user_agent {
                argv.push(format!("--user-agent={agent}"));
            }
            if app.kiosk {
                argv.extend(["--kiosk".into(), app.url.into()]);
            } else {
                argv.push(format!("--app={}", app.url));
            }
        }
        Engine::Firefox => {
            // Firefox has no app mode: a normal window stands in for it. `--name` sets the
            // Wayland app ID. The user agent and DRM go in the profile's user.js.
            argv.extend([
                "--new-instance".into(),
                "--profile".into(),
                profile,
                "--name".into(),
                class,
            ]);
            if app.kiosk {
                argv.push("--kiosk".into());
            }
            argv.push(app.url.into());
        }
    }
    argv
}

/// Creates the app's profile folder and the settings it needs before its first start.
pub fn prepare_profile(browser: &Browser, app: &WebApp) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let profile = profile_dir(browser, app);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&profile)?;
    match browser.engine {
        Engine::Chromium => {
            if let (true, Widevine::Component(module)) = (app.drm, &browser.widevine) {
                let link = profile.join("WidevineCdm");
                if std::fs::symlink_metadata(&link).is_err() {
                    std::os::unix::fs::symlink(module, link)?;
                }
            }
        }
        Engine::Firefox => write_if_changed(&profile.join("user.js"), &firefox_prefs(app))?,
    }
    Ok(profile)
}

fn firefox_prefs(app: &WebApp) -> String {
    let mut prefs = vec![
        ("browser.shell.checkDefaultBrowser", "false".to_string()),
        ("browser.aboutwelcome.enabled", "false".to_string()),
        (
            "datareporting.policy.dataSubmissionPolicyBypassNotification",
            "true".to_string(),
        ),
        ("browser.tabs.warnOnClose", "false".to_string()),
    ];
    if app.drm {
        prefs.push(("media.eme.enabled", "true".into()));
        prefs.push(("media.gmp-widevinecdm.enabled", "true".into()));
    }
    if let Some(agent) = app.user_agent {
        prefs.push((
            "general.useragent.override",
            serde_json::Value::from(agent).to_string(),
        ));
    }
    let mut out = String::from("// Written by Console+ for this web app's profile.\n");
    for (name, value) in prefs {
        out.push_str(&format!("user_pref(\"{name}\", {value});\n"));
    }
    out
}

fn write_if_changed(path: &Path, content: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|current| current == content) {
        return Ok(());
    }
    std::fs::write(path, content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browser(id: &str, engine: Engine, widevine: Widevine) -> Browser {
        Browser {
            id: id.into(),
            name: id.into(),
            engine,
            command: vec![format!("/usr/bin/{id}")],
            profile_root: PathBuf::from("/profiles").join(id),
            widevine,
        }
    }

    fn app(drm: bool, kiosk: bool) -> WebApp<'static> {
        WebApp {
            id: "netflix",
            url: "https://www.netflix.com/",
            kiosk,
            drm,
            user_agent: Some("TV \"Agent\""),
        }
    }

    #[test]
    fn prefers_chromium_and_skips_browsers_without_drm_when_needed() {
        let chromium = browser("chromium", Engine::Chromium, Widevine::Missing);
        let chrome = browser("google-chrome-stable", Engine::Chromium, Widevine::Bundled);
        let firefox = browser("firefox", Engine::Firefox, Widevine::OnDemand);

        let all = [chromium.clone(), chrome.clone(), firefox.clone()];
        assert_eq!(choose(&all, false).unwrap().id, "chromium");
        assert_eq!(choose(&all, true).unwrap().id, "google-chrome-stable");

        let no_widevine = [chromium.clone(), firefox.clone()];
        assert_eq!(choose(&no_widevine, true).unwrap().id, "firefox");
        assert_eq!(
            choose(std::slice::from_ref(&firefox), false).unwrap().id,
            "firefox"
        );
        // Nothing can play DRM: still open something rather than nothing.
        assert_eq!(choose(&[chromium], true).unwrap().id, "chromium");
        assert!(choose(&[], false).is_none());
    }

    #[test]
    fn builds_app_and_kiosk_commands() {
        let chromium = browser("chromium", Engine::Chromium, Widevine::Missing);
        assert_eq!(
            command(&chromium, &app(false, false)),
            [
                "/usr/bin/chromium",
                "--user-data-dir=/profiles/chromium/netflix",
                "--class=consoleplus-netflix",
                "--no-first-run",
                "--no-default-browser-check",
                "--ozone-platform-hint=auto",
                "--user-agent=TV \"Agent\"",
                "--app=https://www.netflix.com/",
            ]
        );
        let kiosk = command(&chromium, &app(false, true));
        assert_eq!(
            kiosk[kiosk.len() - 2..],
            ["--kiosk", "https://www.netflix.com/"]
        );

        let firefox = browser("firefox", Engine::Firefox, Widevine::OnDemand);
        assert_eq!(
            command(&firefox, &app(true, false)),
            [
                "/usr/bin/firefox",
                "--new-instance",
                "--profile",
                "/profiles/firefox/netflix",
                "--name",
                "consoleplus-netflix",
                "https://www.netflix.com/",
            ]
        );
    }

    #[test]
    fn prepares_profiles() {
        let root = tempfile::tempdir().unwrap();
        let module = root.path().join("everyday/WidevineCdm");
        std::fs::create_dir_all(&module).unwrap();

        let mut chromium = browser(
            "chromium",
            Engine::Chromium,
            Widevine::Component(module.clone()),
        );
        chromium.profile_root = root.path().join("chromium");
        let profile = prepare_profile(&chromium, &app(true, false)).unwrap();
        assert_eq!(
            std::fs::read_link(profile.join("WidevineCdm")).unwrap(),
            module
        );
        // A second start leaves the link alone.
        prepare_profile(&chromium, &app(true, false)).unwrap();

        let mut firefox = browser("firefox", Engine::Firefox, Widevine::OnDemand);
        firefox.profile_root = root.path().join("firefox");
        let profile = prepare_profile(&firefox, &app(true, false)).unwrap();
        let prefs = std::fs::read_to_string(profile.join("user.js")).unwrap();
        assert!(prefs.contains("user_pref(\"media.eme.enabled\", true);"));
        assert!(prefs.contains(r#"user_pref("general.useragent.override", "TV \"Agent\"");"#));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&profile).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
}
