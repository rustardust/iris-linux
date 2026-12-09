use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use iris_api::v2::Capability;
use iris_api::{CommandSpec, UiThemeSpec};
use iris_core::media_uri::MediaUri;
use iris_core::player::{
    Chapter, Command as PlayerCommand, ExternalTrack, MonitorLutFilter, PlaybackState,
    ScopedPlayback,
};
use iris_core::settings::Settings;

use crate::playback::{PlayerProgress, SessionPort};

pub(super) struct TempDir(pub PathBuf);

impl TempDir {
    pub(super) fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "iris-app-catalog-test-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        Self(iris_core::library::safe_resolve_path(&dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[track_caller]
pub(super) fn wait_until(label: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {label}");
        thread::sleep(Duration::from_millis(5));
    }
}

pub(super) struct FakePlayer {
    pub state: PlaybackState,
    pub local_path: Option<PathBuf>,
    pub uri: Option<MediaUri>,
    pub title: Option<String>,
    pub share_identity: bool,
    pub scoped: Option<Arc<ScopedPlayback>>,
    pub progress: Option<PlayerProgress>,
}

impl Default for FakePlayer {
    fn default() -> Self {
        Self {
            state: PlaybackState {
                loaded: true,
                duration: 120.0,
                time_pos: 12.5,
                ..Default::default()
            },
            local_path: None,
            uri: None,
            title: None,
            share_identity: true,
            scoped: None,
            progress: None,
        }
    }
}

impl SessionPort for FakePlayer {
    type Update = ();

    fn kind(&self) -> Option<iris_core::library::Kind> {
        Some(iris_core::library::Kind::Video)
    }

    fn current(&self) -> Option<&Path> {
        self.local_path.as_deref()
    }

    fn current_media_uri(&self) -> Option<MediaUri> {
        self.uri.clone()
    }

    fn current_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn may_share_current_identity(&self) -> bool {
        self.share_identity
    }

    fn state(&self) -> &PlaybackState {
        &self.state
    }

    fn has_scoped_stream(&self) -> bool {
        self.scoped.is_some()
    }

    fn progress(&self) -> Option<PlayerProgress> {
        self.progress.clone()
    }

    fn execute(&mut self, _command: PlayerCommand) -> anyhow::Result<()> {
        Ok(())
    }

    fn open_scoped(
        &mut self,
        scoped: Arc<ScopedPlayback>,
        uri: MediaUri,
        _settings: &Settings,
        _resume: f64,
    ) -> anyhow::Result<()> {
        self.title = Some(scoped.title.clone());
        self.scoped = Some(scoped);
        self.uri = Some(uri);
        Ok(())
    }

    fn set_private_identity(&mut self, private: bool) {
        self.share_identity = !private;
    }

    fn stop(&mut self) -> anyhow::Result<()> {
        if let Some(s) = self.scoped.take() {
            s.stream.stop();
        }
        Ok(())
    }

    fn release_scoped(&mut self) {
        if let Some(s) = self.scoped.take() {
            s.stream.stop();
        }
    }

    fn set_plugin_timeline(&mut self, _owner: String, _chapters: &[Chapter]) -> anyhow::Result<()> {
        Ok(())
    }

    fn attach_plugin_track(&mut self, _track: Arc<dyn ExternalTrack>) -> anyhow::Result<()> {
        Ok(())
    }

    fn revoke_plugin_tracks(&mut self, _owner: &str) {}

    fn set_monitor_lut(
        &mut self,
        _filter: Option<Arc<dyn MonitorLutFilter>>,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    fn flush_deferred(&mut self) {}
}

pub(super) struct LoopbackMediaServer {
    pub url: String,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl LoopbackMediaServer {
    pub(super) fn start(body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let worker = thread::spawn(move || {
            while !stop_flag.load(Ordering::Acquire) {
                if let Ok((mut sock, _)) = listener.accept() {
                    let _ = sock.set_nonblocking(false);
                    let _ = sock.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut buf = [0u8; 1024];
                    let _ = sock.read(&mut buf);
                    let _ = write!(
                        sock,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(&body);
                } else {
                    thread::sleep(Duration::from_millis(2));
                }
            }
        });
        Self {
            url,
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for LoopbackMediaServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.url.trim_start_matches("http://"));
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
