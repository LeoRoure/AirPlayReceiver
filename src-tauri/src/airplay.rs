//! Supervision du processus UxPlay : lancement, arrêt, journal et état de connexion.
//! Ce module ne dépend pas de Tauri : il prévient l'appelant par la fonction `notify`.

use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const LOG_LINES: usize = 2000;
const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Waiting,
    Connected,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Status {
    pub state: State,
    pub device: Option<String>,
    pub message: Option<String>,
    /// Code à taper sur un iPhone pas encore enregistré.
    pub pin: Option<String>,
    /// Taille de l'image affichée : elle change quand l'iPhone pivote, ou avec la touche R.
    pub video: Option<(u32, u32)>,
}

pub enum Update {
    Status(Status),
    Log(String),
}

/// État déduit des lignes écrites par UxPlay.
#[derive(Default)]
struct Tracker {
    status: Status,
    /// Connexions TCP ouvertes : l'iPhone en utilise plusieurs à la fois.
    sockets: u32,
    ready: bool,
    fatal: Option<String>,
    /// Taille envoyée par l'iPhone, et quarts de tour demandés dans la fenêtre vidéo.
    size: Option<(u32, u32)>,
    turns: u32,
}

impl Tracker {
    fn feed(&mut self, line: &str) {
        let has = |needle: &str| line.contains(needle);

        if let Some((_, rest)) = line.split_once("CLIENT MUST NOW ENTER PIN = \"") {
            // Seulement des chiffres : la ligne vient d'un programme qui parle au réseau.
            let code: String = rest.chars().take_while(char::is_ascii_digit).take(8).collect();
            self.status.pin = (!code.is_empty()).then_some(code);
        } else if let Some((_, size)) = line.split_once("raop_rtp_mirror video size ") {
            let parse = |(w, h): (&str, &str)| Some((w.parse().ok()?, h.parse().ok()?));
            self.size = size.trim().split_once('x').and_then(parse).filter(|&(w, h)| w > 0 && h > 0);
            self.orient();
        } else if let Some((_, turns)) = line.split_once("video turned ") {
            self.turns = turns.trim().parse().unwrap_or(0);
            self.orient();
        } else if has("registered new client") {
            self.status.pin = None;
        } else if has("Initialized server socket") {
            self.ready = true;
            self.set(State::Waiting);
        } else if let Some((_, rest)) = line.split_once("connection request from ") {
            let device = rest.split(" with deviceID").next().unwrap_or(rest).trim();
            self.status.device = Some(device.to_string());
        } else if has("Accepted IPv4 client") || has("Accepted IPv6 client") {
            self.sockets += 1;
        } else if has("Begin streaming to GStreamer") || has("raop_rtp_mirror starting mirroring") {
            self.status.pin = None;
            self.set(State::Connected);
        } else if has("Connection closed on socket") {
            self.sockets = self.sockets.saturating_sub(1);
            if self.sockets == 0 {
                self.disconnected();
            }
        } else if has("lost connection with client") {
            self.sockets = 0;
            self.disconnected();
        } else if let Some(message) = explain_error(line) {
            self.fatal = Some(message.to_string());
            self.status.message = self.fatal.clone();
            self.status.state = State::Error;
        }
    }

    fn orient(&mut self) {
        self.status.video = self.size.map(|(w, h)| if self.turns % 2 == 1 { (h, w) } else { (w, h) });
    }

    fn set(&mut self, state: State) {
        self.status.state = state;
        self.status.message = None;
    }

    fn disconnected(&mut self) {
        if self.ready && self.status.state != State::Error {
            self.status.device = None;
            self.status.video = None;
            self.size = None;
            self.turns = 0;
            self.set(State::Waiting);
        }
    }
}

fn explain_error(line: &str) -> Option<&'static str> {
    // « Error initialising IPv6 socket » n'est qu'un avertissement : ne pas le prendre ici.
    if line.contains("Error initialising socket") || line.contains("Error listening to IPv") {
        Some("Ports AirPlay déjà utilisés par un autre programme (7000, 7001 ou 7100).")
    } else if line.contains("gst_parse_launch failed") || line.contains("Failed to initialize GStreamer") {
        Some("GStreamer n'a pas pu créer la vidéo : plugin manquant ou sortie vidéo incompatible.")
    } else if line.contains("dnssd_register") || line.contains("Could not initialize dnssd") {
        Some("Annonce réseau impossible : vérifier le service Bonjour.")
    } else {
        None
    }
}

#[derive(Default)]
struct Inner {
    child: Option<Child>,
    /// Change à chaque lancement ou arrêt, pour ignorer les lecteurs d'un ancien processus.
    generation: u64,
    tracker: Tracker,
    logs: VecDeque<String>,
    restarts: Vec<Instant>,
}

impl Inner {
    fn push_log(&mut self, line: String) {
        if self.logs.len() == LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
    }
}

type Notify = Arc<dyn Fn(Update) + Send + Sync>;

#[derive(Clone)]
pub struct Airplay {
    inner: Arc<Mutex<Inner>>,
    notify: Notify,
    job: Arc<job::Job>,
}

#[derive(Clone)]
pub struct Launch {
    pub program: std::path::PathBuf,
    pub args: Vec<String>,
}

impl Launch {
    /// Version livrée avec l'application (dossier `uxplay`) : n'utiliser que ses propres plugins.
    fn isolate_gstreamer(&self, command: &mut Command) {
        let Some(root) = self.program.parent().and_then(Path::parent) else {
            return;
        };
        if !root.ends_with("uxplay") {
            return;
        }
        command
            .env("GST_PLUGIN_SYSTEM_PATH_1_0", root.join("lib").join("gstreamer-1.0"))
            .env_remove("GST_PLUGIN_PATH_1_0")
            .env_remove("GST_PLUGIN_PATH")
            .env(
                "GST_PLUGIN_SCANNER_1_0",
                root.join(r"libexec\gstreamer-1.0\gst-plugin-scanner.exe"),
            );
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let registry = Path::new(&local).join(r"fr.airplayreceiver.desktop\gstreamer.bin");
            command.env("GST_REGISTRY_1_0", registry);
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        self.isolate_gstreamer(&mut command);
        // Les DLL et plugins GStreamer sont à côté de uxplay.exe.
        if let Some(dir) = self.program.parent().filter(|d| d.is_dir()) {
            let old = std::env::var_os("PATH").unwrap_or_default();
            let paths = std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&old));
            if let Ok(path) = std::env::join_paths(paths) {
                command.env("PATH", path);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de console
        }
        command
    }
}

impl Airplay {
    pub fn new(notify: impl Fn(Update) + Send + Sync + 'static) -> Self {
        Self {
            inner: Arc::default(),
            notify: Arc::new(notify),
            job: Arc::new(job::Job::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        self.lock().tracker.status.clone()
    }

    pub fn logs(&self) -> Vec<String> {
        self.lock().logs.iter().cloned().collect()
    }

    pub fn pid(&self) -> Option<u32> {
        self.lock().child.as_ref().map(Child::id)
    }

    pub fn is_running(&self) -> bool {
        self.lock().child.is_some()
    }

    pub fn start(&self, launch: Launch) -> Result<(), String> {
        self.stop();
        self.lock().restarts.clear();
        self.spawn(launch, None)
    }

    pub fn stop(&self) {
        let child = {
            let mut inner = self.lock();
            inner.generation += 1;
            inner.tracker = Tracker::default();
            inner.child.take()
        };
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
        }
        (self.notify)(Update::Status(Status::default()));
    }

    /// Signale une erreur survenue avant le lancement (ex. : uxplay.exe introuvable).
    pub fn fail(&self, message: &str) {
        let status = {
            let mut inner = self.lock();
            inner.tracker.status = Status {
                state: State::Error,
                device: None,
                message: Some(message.to_string()),
                pin: None,
                video: None,
            };
            inner.tracker.status.clone()
        };
        (self.notify)(Update::Status(status));
    }

    /// `expected` : génération attendue pour une relance automatique ; abandonne si elle a changé.
    fn spawn(&self, launch: Launch, expected: Option<u64>) -> Result<(), String> {
        let header = format!("> {} {}", launch.program.display(), launch.args.join(" "));
        let (generation, stdout, stderr, status) = {
            let mut inner = self.lock();
            if expected.is_some_and(|g| g != inner.generation) || inner.child.is_some() {
                return Ok(());
            }
            let mut child = launch
                .command()
                .spawn()
                .map_err(|e| format!("Impossible de lancer {} : {e}", file_name(&launch.program)))?;
            self.job.adopt(&child);
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            inner.child = Some(child);
            inner.generation += 1;
            inner.tracker = Tracker::default();
            inner.tracker.status.state = State::Starting;
            inner.push_log(header.clone());
            (inner.generation, stdout, stderr, inner.tracker.status.clone())
        };
        (self.notify)(Update::Log(header));
        (self.notify)(Update::Status(status));

        if let Some(stderr) = stderr {
            let this = self.clone();
            std::thread::spawn(move || this.read_lines(stderr, generation));
        }
        if let Some(stdout) = stdout {
            let this = self.clone();
            std::thread::spawn(move || {
                this.read_lines(stdout, generation);
                this.on_exit(generation, launch);
            });
        }
        Ok(())
    }

    fn read_lines(&self, stream: impl Read, generation: u64) {
        let mut reader = BufReader::new(stream);
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            match reader.read_until(b'\n', &mut bytes) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&bytes).trim_end().to_string();
            if line.is_empty() {
                continue;
            }
            let changed = {
                let mut inner = self.lock();
                if inner.generation != generation {
                    return;
                }
                inner.push_log(line.clone());
                let before = inner.tracker.status.clone();
                inner.tracker.feed(&line);
                (before != inner.tracker.status).then(|| inner.tracker.status.clone())
            };
            (self.notify)(Update::Log(line));
            if let Some(status) = changed {
                (self.notify)(Update::Status(status));
            }
        }
    }

    /// Fin de processus non demandée : relance s'il avait bien démarré, sinon erreur.
    fn on_exit(&self, generation: u64, launch: Launch) {
        let child = {
            let mut inner = self.lock();
            if inner.generation != generation {
                return;
            }
            inner.child.take()
        };
        let code = child
            .and_then(|mut c| c.wait().ok())
            .and_then(|s| s.code())
            .map_or("inconnu".to_string(), |c| c.to_string());

        let (status, restart) = {
            let mut inner = self.lock();
            if inner.generation != generation {
                return;
            }
            inner.restarts.retain(|t| t.elapsed() < RESTART_WINDOW);
            let restart = inner.tracker.ready
                && inner.tracker.fatal.is_none()
                && inner.restarts.len() < MAX_RESTARTS;
            if restart {
                inner.restarts.push(Instant::now());
            }
            let message = inner.tracker.fatal.clone().unwrap_or_else(|| {
                format!("UxPlay s'est arrêté (code {code}). Voir le journal.")
            });
            inner.tracker.status = Status {
                state: if restart { State::Starting } else { State::Error },
                device: None,
                message: Some(message),
                pin: None,
                video: None,
            };
            (inner.tracker.status.clone(), restart)
        };
        (self.notify)(Update::Status(status));

        if restart {
            std::thread::sleep(Duration::from_secs(1));
            if let Err(error) = self.spawn(launch, Some(generation)) {
                self.fail(&error);
            }
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Objet de travail Windows : UxPlay est tué même si l'application plante.
#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::*;

    pub struct Job(usize);

    impl Job {
        pub fn new() -> Self {
            // SAFETY : la structure est initialisée à zéro puis passée avec sa taille exacte.
            unsafe {
                let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if !handle.is_null() {
                    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                    SetInformationJobObject(
                        handle,
                        JobObjectExtendedLimitInformation,
                        &info as *const _ as *const _,
                        std::mem::size_of_val(&info) as u32,
                    );
                }
                Self(handle as usize)
            }
        }

        pub fn adopt(&self, child: &std::process::Child) {
            if self.0 != 0 {
                // SAFETY : les deux poignées sont valides tant que `self` et `child` vivent.
                unsafe { AssignProcessToJobObject(self.0 as HANDLE, child.as_raw_handle() as HANDLE) };
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            if self.0 != 0 {
                // SAFETY : poignée créée par `new`, fermée une seule fois.
                unsafe { CloseHandle(self.0 as HANDLE) };
            }
        }
    }
}

#[cfg(not(windows))]
mod job {
    pub struct Job;
    impl Job {
        pub fn new() -> Self {
            Job
        }
        pub fn adopt(&self, _: &std::process::Child) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(tracker: &mut Tracker, lines: &[&str]) {
        lines.iter().for_each(|l| tracker.feed(l));
    }

    #[test]
    fn follows_a_whole_session() {
        let mut t = Tracker::default();
        feed(&mut t, &["Initialized server socket(s)"]);
        assert_eq!(t.status.state, State::Waiting);

        feed(&mut t, &[
            "Accepted IPv4 client on socket 620, port 7000",
            "connection request from iPhone de Test (iPhone15,2) with deviceID = AA:BB",
            "Accepted IPv4 client on socket 744, port 7000",
            "Begin streaming to GStreamer video pipeline",
        ]);
        assert_eq!(t.status.state, State::Connected);
        assert_eq!(t.status.device.as_deref(), Some("iPhone de Test (iPhone15,2)"));

        feed(&mut t, &["raop_rtp_mirror video size 1920x886"]);
        assert_eq!(t.status.video, Some((1920, 886)));
        feed(&mut t, &["video turned 1"]);
        assert_eq!(t.status.video, Some((886, 1920)));
        feed(&mut t, &["video turned 2"]);
        assert_eq!(t.status.video, Some((1920, 886)));

        feed(&mut t, &["Connection closed on socket 620"]);
        assert_eq!(t.status.state, State::Connected);
        feed(&mut t, &["Connection closed on socket 744"]);
        assert_eq!(t.status.state, State::Waiting);
        assert_eq!(t.status.device, None);
        assert_eq!(t.status.video, None);
    }

    #[test]
    fn only_fatal_lines_raise_an_error() {
        let mut t = Tracker::default();
        feed(&mut t, &["*** WARNING: Error initialising IPv6 socket 10047"]);
        assert_ne!(t.status.state, State::Error);
        feed(&mut t, &["*** ERROR: Error initialising socket 10048"]);
        assert_eq!(t.status.state, State::Error);
    }

    #[test]
    fn shows_the_pin_until_the_iphone_is_registered() {
        let mut t = Tracker::default();
        feed(&mut t, &["*** CLIENT MUST NOW ENTER PIN = \"0427\" AS AIRPLAY PASSWORD"]);
        assert_eq!(t.status.pin.as_deref(), Some("0427"));
        feed(&mut t, &["registered new client: iPhone DeviceID = AA:BB PK = "]);
        assert_eq!(t.status.pin, None);
    }

    #[cfg(windows)]
    fn fake(script: &str) -> Launch {
        Launch {
            program: "cmd.exe".into(),
            args: vec!["/D".into(), "/C".into(), script.into()],
        }
    }

    #[cfg(windows)]
    fn wait_for(airplay: &Airplay, state: State) {
        let start = Instant::now();
        while airplay.status().state != state {
            assert!(start.elapsed() < Duration::from_secs(10), "état resté {:?}", airplay.status());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(windows)]
    #[test]
    fn reads_a_live_process_and_stops_it() {
        let airplay = Airplay::new(|_| {});
        airplay
            .start(fake("echo Initialized server socket& ping -n 30 127.0.0.1 >nul"))
            .unwrap();
        wait_for(&airplay, State::Waiting);
        airplay.stop();
        assert_eq!(airplay.status().state, State::Stopped);
        assert!(!airplay.is_running());
    }

    #[cfg(windows)]
    #[test]
    fn a_process_that_dies_before_ready_is_an_error() {
        let airplay = Airplay::new(|_| {});
        airplay.start(fake("exit 3")).unwrap();
        wait_for(&airplay, State::Error);
        assert!(airplay.status().message.unwrap().contains("code 3"));
    }
}
