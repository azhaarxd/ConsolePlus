//! A polkit authentication agent, so password prompts from settings and apps appear inside
//! Console+ instead of in a separate window.
//!
//! polkitd calls `BeginAuthentication` on the registered agent. The agent never checks the
//! password itself: it hands the user name and the request's cookie to
//! `polkit-agent-helper-1` (through polkit's socket-activated helper, or the setuid binary
//! where that's how polkit is installed), relays the helper's PAM prompts to the user and
//! the user's answers back, and the helper tells polkitd the result.

use crate::{
    model::{DeckError, Result},
    system,
};
use serde::Serialize;
use std::{collections::HashMap, future::Future, path::Path, pin::Pin, sync::Arc};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::UnixStream,
    process::{Child, Command},
};
use zbus::{
    message::Header,
    names::BusName,
    zvariant::{OwnedValue, Value},
    Connection, Proxy,
};

pub const AGENT_PATH: &str = "/com/consoleplus/PolkitAgent";
const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
const HELPER: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";
const POLKITD: &str = "org.freedesktop.PolicyKit1";

/// One request for a password, as the UI shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub cookie: String,
    pub action_id: String,
    /// What the password is for, written by the program that asked.
    pub message: String,
    pub icon_name: String,
    /// The account whose password is asked for.
    pub user: String,
    /// That account's full name, when it has one.
    pub user_name: String,
}

/// Who the agent answers for: a login session, or (for tests) a single process.
pub enum Subject {
    Session(String),
    #[cfg_attr(not(test), allow(dead_code))]
    Process {
        pid: u32,
        start_time: u64,
        uid: u32,
    },
}

impl Subject {
    fn to_dbus(&self) -> (&'static str, HashMap<&'static str, Value<'static>>) {
        match self {
            Subject::Session(id) => (
                "unix-session",
                HashMap::from([("session-id", Value::from(id.clone()))]),
            ),
            Subject::Process {
                pid,
                start_time,
                uid,
            } => (
                "unix-process",
                HashMap::from([
                    ("pid", Value::from(*pid)),
                    ("start-time", Value::from(*start_time)),
                    ("uid", Value::from(*uid as i32)),
                ]),
            ),
        }
    }
}

/// The login session this process belongs to, or failing that the user's display session.
pub async fn current_session() -> Option<String> {
    if let Some(id) = std::env::var("XDG_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
    {
        return Some(id);
    }
    let bus = Connection::system().await.ok()?;
    let session = Proxy::new(
        &bus,
        "org.freedesktop.login1",
        "/org/freedesktop/login1/session/auto",
        "org.freedesktop.login1.Session",
    )
    .await
    .ok()?;
    session.get_property::<String>("Id").await.ok()
}

/// When a process started, in clock ticks since boot (field 22 of /proc/PID/stat).
#[cfg_attr(not(test), allow(dead_code))]
pub async fn process_start_time(pid: u32) -> Option<u64> {
    let stat = tokio::fs::read_to_string(format!("/proc/{pid}/stat"))
        .await
        .ok()?;
    // The command name can hold spaces and parentheses; the fields after it can't.
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(19)?.parse().ok()
}

/// This process's real user id.
pub fn own_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Which of the offered identities to authenticate as: the user themselves when allowed,
/// otherwise the first administrator that isn't root, otherwise root.
fn pick_identity(
    identities: &[(String, HashMap<String, OwnedValue>)],
    own: Option<u32>,
) -> Option<u32> {
    let uids: Vec<u32> = identities
        .iter()
        .filter(|(kind, _)| kind == "unix-user")
        .filter_map(|(_, details)| details.get("uid")?.downcast_ref::<u32>().ok())
        .collect();
    own.filter(|own| uids.contains(own))
        .or_else(|| uids.iter().copied().find(|uid| *uid != 0))
        .or_else(|| uids.first().copied())
}

/// The account name and full name for `uid`, through NSS (so systemd-homed and directory
/// accounts work as well as /etc/passwd).
async fn account(uid: u32) -> Option<(String, String)> {
    let out = system::output("getent", &["passwd", &uid.to_string()])
        .await
        .ok()?;
    let entry = String::from_utf8_lossy(&out.stdout);
    let mut fields = entry.trim_end().split(':');
    let name = fields.next().filter(|name| !name.is_empty())?.to_string();
    let gecos = fields.nth(3).unwrap_or_default();
    let full = gecos
        .split(',')
        .next()
        .filter(|full| !full.trim().is_empty())
        .unwrap_or(&name);
    Some((name.clone(), full.trim().to_string()))
}

pub type Authenticate =
    Arc<dyn Fn(Request) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;
pub type Cancel = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum AgentError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    Cancelled(String),
    NotAuthorized(String),
}

struct Agent {
    authenticate: Authenticate,
    cancel: Cancel,
}

/// Only polkitd may start or cancel a prompt: anything else could put words of its choosing
/// in front of a password field.
async fn from_polkitd(
    connection: &Connection,
    header: &Header<'_>,
) -> std::result::Result<(), AgentError> {
    let owner = zbus::fdo::DBusProxy::new(connection)
        .await?
        .get_name_owner(BusName::try_from(POLKITD).map_err(zbus::Error::from)?)
        .await
        .map_err(zbus::Error::from)?;
    match header.sender() {
        Some(sender) if sender.as_str() == owner.as_str() => Ok(()),
        _ => Err(AgentError::NotAuthorized(
            "Only polkit may use this agent.".into(),
        )),
    }
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        action_id: String,
        message: String,
        icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> std::result::Result<(), AgentError> {
        from_polkitd(connection, &header).await?;
        let uid = pick_identity(&identities, own_uid())
            .ok_or_else(|| AgentError::Failed("No account can approve this.".into()))?;
        let (user, user_name) = account(uid)
            .await
            .ok_or_else(|| AgentError::Failed(format!("No account with user id {uid}.")))?;
        let request = Request {
            cookie,
            action_id,
            message,
            icon_name,
            user,
            user_name,
        };
        if (self.authenticate)(request).await {
            Ok(())
        } else {
            Err(AgentError::Cancelled("The request was dismissed.".into()))
        }
    }

    async fn cancel_authentication(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        cookie: String,
    ) -> std::result::Result<(), AgentError> {
        from_polkitd(connection, &header).await?;
        (self.cancel)(cookie);
        Ok(())
    }
}

fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "C".into())
}

fn authority(connection: &Connection) -> impl Future<Output = zbus::Result<Proxy<'static>>> + '_ {
    Proxy::new(
        connection,
        POLKITD,
        "/org/freedesktop/PolicyKit1/Authority",
        "org.freedesktop.PolicyKit1.Authority",
    )
}

/// Serves the agent on a new system bus connection and registers it for `subject`. Keep the
/// connection: dropping it unregisters the agent. polkitd takes the agent's path as a string
/// (`s`), not an object path.
pub async fn register(
    subject: &Subject,
    authenticate: Authenticate,
    cancel: Cancel,
) -> Result<Connection> {
    let failed = |error: zbus::Error| {
        DeckError::new(
            "polkit",
            format!("Couldn't register the password prompt: {error}"),
        )
    };
    let connection = Connection::system().await.map_err(failed)?;
    connection
        .object_server()
        .at(
            AGENT_PATH,
            Agent {
                authenticate,
                cancel,
            },
        )
        .await
        .map_err(failed)?;
    authority(&connection)
        .await
        .map_err(failed)?
        .call::<_, _, ()>(
            "RegisterAuthenticationAgent",
            &(subject.to_dbus(), locale(), AGENT_PATH),
        )
        .await
        .map_err(failed)?;
    Ok(connection)
}

#[cfg_attr(not(test), allow(dead_code))]
pub async fn unregister(connection: &Connection, subject: &Subject) -> Result<()> {
    let failed = |error: zbus::Error| {
        DeckError::new(
            "polkit",
            format!("Couldn't unregister the password prompt: {error}"),
        )
    };
    authority(connection)
        .await
        .map_err(failed)?
        .call::<_, _, ()>(
            "UnregisterAuthenticationAgent",
            &(subject.to_dbus(), AGENT_PATH),
        )
        .await
        .map_err(failed)
}

/// What the helper says, one line at a time.
#[derive(Debug, PartialEq)]
pub enum HelperLine {
    /// A question to answer: the password when `echo` is false.
    Prompt {
        text: String,
        echo: bool,
    },
    Error(String),
    Info(String),
    Success,
    Failure,
}

/// GLib's `g_strcompress`, which undoes the helper's `g_strescape`.
fn strcompress(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' || i + 1 == bytes.len() {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        match bytes[i] {
            b'0'..=b'7' => {
                let mut value: u32 = 0;
                let start = i;
                while i < bytes.len() && i < start + 3 && (b'0'..=b'7').contains(&bytes[i]) {
                    value = value * 8 + u32::from(bytes[i] - b'0');
                    i += 1;
                }
                out.push(value as u8);
                continue;
            }
            b'b' => out.push(b'\x08'),
            b'f' => out.push(b'\x0c'),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'v' => out.push(b'\x0b'),
            other => out.push(other),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads one helper line as libpolkit-agent does: unescape the whole line, then match its
/// prefix. Anything unrecognised ends the attempt.
pub fn parse_line(line: &str) -> HelperLine {
    let line = strcompress(line.trim_end_matches('\n'));
    let text = |prefix: &str| {
        line.strip_prefix(prefix)
            .map(|text| text.trim_end().to_string())
    };
    if let Some(text) = text("PAM_PROMPT_ECHO_OFF ") {
        HelperLine::Prompt { text, echo: false }
    } else if let Some(text) = text("PAM_PROMPT_ECHO_ON ") {
        HelperLine::Prompt { text, echo: true }
    } else if let Some(text) = text("PAM_ERROR_MSG ") {
        HelperLine::Error(text)
    } else if let Some(text) = text("PAM_TEXT_INFO ") {
        HelperLine::Info(text)
    } else if line.starts_with("SUCCESS") {
        HelperLine::Success
    } else {
        HelperLine::Failure
    }
}

/// One authentication attempt through polkit-agent-helper-1.
pub struct Helper {
    reader: Box<dyn AsyncBufRead + Unpin + Send>,
    writer: Box<dyn AsyncWrite + Unpin + Send>,
    /// The spawned setuid helper, killed with the attempt.
    _child: Option<Child>,
}

impl Helper {
    pub async fn start(user: &str, cookie: &str) -> Result<Helper> {
        let failed = |error: std::io::Error| {
            DeckError::new("polkit", format!("Couldn't start authentication: {error}"))
        };
        if [user, cookie]
            .iter()
            .any(|value| value.is_empty() || value.contains(['\n', '\0']))
        {
            return Err(DeckError::new("polkit", "Invalid authentication request."));
        }
        if Path::new(HELPER_SOCKET).exists() {
            match UnixStream::connect(HELPER_SOCKET).await {
                Ok(stream) => {
                    let (reader, mut writer) = stream.into_split();
                    writer
                        .write_all(format!("{user}\n{cookie}\n").as_bytes())
                        .await
                        .map_err(failed)?;
                    return Ok(Helper {
                        reader: Box::new(BufReader::new(reader)),
                        writer: Box::new(writer),
                        _child: None,
                    });
                }
                Err(error) => {
                    eprintln!("Console+: polkit helper socket: {error}; trying the setuid helper")
                }
            }
        }
        let mut child = Command::new(HELPER)
            .arg(user)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(failed)?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(DeckError::new(
                "polkit",
                "The authentication helper has no pipes.",
            ));
        };
        stdin
            .write_all(format!("{cookie}\n").as_bytes())
            .await
            .map_err(failed)?;
        Ok(Helper {
            reader: Box::new(BufReader::new(stdout)),
            writer: Box::new(stdin),
            _child: Some(child),
        })
    }

    /// The next line, or Failure when the helper has gone.
    pub async fn next(&mut self) -> HelperLine {
        let mut line = String::new();
        match self.reader.read_line(&mut line).await {
            Ok(0) | Err(_) => HelperLine::Failure,
            Ok(_) => parse_line(&line),
        }
    }

    /// Answers the current prompt. The helper reads one line, so only the first line is sent.
    pub async fn respond(&mut self, answer: &str) -> Result<()> {
        let answer = answer.split('\n').next().unwrap_or_default();
        let mut bytes = Vec::with_capacity(answer.len() + 1);
        bytes.extend_from_slice(answer.as_bytes());
        bytes.push(b'\n');
        let sent = self.writer.write_all(&bytes).await;
        bytes.fill(0);
        sent.map_err(|error| DeckError::new("polkit", format!("Couldn't send the answer: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_helper_lines() {
        assert_eq!(
            parse_line("PAM_PROMPT_ECHO_OFF Password: \n"),
            HelperLine::Prompt {
                text: "Password:".into(),
                echo: false
            }
        );
        assert_eq!(
            parse_line("PAM_TEXT_INFO Place your finger on the reader\\nthen lift it"),
            HelperLine::Info("Place your finger on the reader\nthen lift it".into())
        );
        // g_strescape writes non-ASCII bytes in octal.
        assert_eq!(
            parse_line("PAM_ERROR_MSG Mot de passe \\303\\251chou\\303\\251 \\\"x\\\" \\\\"),
            HelperLine::Error("Mot de passe échoué \"x\" \\".into())
        );
        assert_eq!(parse_line("SUCCESS\n"), HelperLine::Success);
        assert_eq!(parse_line("FAILURE\n"), HelperLine::Failure);
        assert_eq!(parse_line("something else"), HelperLine::Failure);
    }

    #[test]
    fn prefers_the_users_own_identity() {
        let user = |uid: u32| {
            (
                "unix-user".to_string(),
                HashMap::from([("uid".to_string(), OwnedValue::from(uid))]),
            )
        };
        let group = (
            "unix-group".to_string(),
            HashMap::from([("gid".to_string(), OwnedValue::from(10u32))]),
        );
        let offered = vec![group, user(0), user(1001), user(1000)];
        assert_eq!(pick_identity(&offered, Some(1000)), Some(1000));
        assert_eq!(pick_identity(&offered, Some(1002)), Some(1001));
        assert_eq!(pick_identity(&[user(0)], Some(1000)), Some(0));
        assert_eq!(pick_identity(&[], Some(1000)), None);
    }

    /// Against the real polkitd: registers for a throwaway process, has polkit ask to
    /// authorise it, and dismisses the request without starting PAM, so no password is
    /// asked and no failed attempt is recorded.
    #[test]
    #[ignore = "talks to polkitd; run with --ignored"]
    fn polkitd_calls_the_agent() {
        tauri::async_runtime::block_on(async {
            let mut child = Command::new("sleep")
                .arg("30")
                .kill_on_drop(true)
                .spawn()
                .unwrap();
            let pid = child.id().unwrap();
            let start_time = process_start_time(pid).await.unwrap();
            let uid = own_uid().unwrap();
            let subject = Subject::Process {
                pid,
                start_time,
                uid,
            };
            let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
            let record = seen.clone();
            let authenticate: Authenticate = Arc::new(move |request| {
                record.lock().unwrap().push(request);
                Box::pin(async { false })
            });
            let connection = register(&subject, authenticate, Arc::new(|_| {}))
                .await
                .unwrap();
            let out = Command::new("pkcheck")
                .args([
                    "--action-id",
                    "org.freedesktop.policykit.exec",
                    "--allow-user-interaction",
                ])
                .args(["--process", &format!("{pid},{start_time},{uid}")])
                .output()
                .await
                .unwrap();
            unregister(&connection, &subject).await.unwrap();
            let _ = child.kill().await;
            let seen = seen.lock().unwrap();
            let said = String::from_utf8_lossy(&out.stderr);
            assert_eq!(
                seen.len(),
                1,
                "polkitd didn't call the agent; pkcheck said: {said}"
            );
            assert_eq!(seen[0].action_id, "org.freedesktop.policykit.exec");
            assert!(!seen[0].cookie.is_empty() && !seen[0].user.is_empty());
            assert!(
                !out.status.success(),
                "a dismissed request must not authorise"
            );
            println!(
                "polkitd asked for {} ({}): {:?}; pkcheck: {}",
                seen[0].user,
                seen[0].user_name,
                seen[0].message,
                said.trim()
            );
        });
    }

    #[test]
    fn reads_process_start_time() {
        let pid = std::process::id();
        let start = tauri::async_runtime::block_on(process_start_time(pid));
        assert!(start.is_some_and(|ticks| ticks > 0));
        assert!(own_uid().is_some());
    }
}
