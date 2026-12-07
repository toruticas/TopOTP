//! A synchronous lease protects the vault before native adapters are created.
//! Its user-scoped channel accepts only a fixed show request and acknowledges it.
use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, DirBuilder, File, OpenOptions, TryLockError},
    hash::{Hash, Hasher},
    io::{self, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const SHOW: [u8; 1] = *b"S";
const ACK: [u8; 1] = *b"K";

#[derive(Default)]
pub struct OpenRequests {
    ready: AtomicBool,
    pending: AtomicBool,
}
impl OpenRequests {
    pub fn request(&self) -> bool {
        self.pending.store(true, Ordering::SeqCst);
        self.ready.load(Ordering::SeqCst) && self.pending.swap(false, Ordering::SeqCst)
    }
    pub fn mark_ready(&self) -> bool {
        self.ready.store(true, Ordering::SeqCst);
        self.pending.swap(false, Ordering::SeqCst)
    }
}

pub enum Claim {
    Owner(Lease),
    Forwarded,
}
pub struct Lease {
    // Keep the file descriptor until after the channel has stopped. The file
    // itself remains in place, so a new process cannot lock another inode.
    _file: File,
    socket: PathBuf,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.socket);
    }
}

fn private_socket_dir(root: &Path, uid: u32) -> io::Result<PathBuf> {
    let mut hash = DefaultHasher::new();
    root.hash(&mut hash);
    // Unix socket addresses are short on macOS. The application data directory
    // stays user scoped; only its opaque fingerprint appears in /tmp.
    let path = PathBuf::from(format!("/tmp/topotp-{uid}-{:016x}", hash.finish()));
    match DirBuilder::new().mode(0o700).create(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Diretório de instância indisponível",
        ));
    }
    Ok(path)
}

pub fn claim(root: &Path, request_show: impl Fn() + Send + 'static) -> io::Result<Claim> {
    fs::create_dir_all(root)?;
    let root = fs::canonicalize(root)?;
    let uid = fs::metadata(&root)?.uid();
    let socket = private_socket_dir(&root, uid)?.join("show.sock");
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(root.join("instance.lock"))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            forward(&socket)?;
            return Ok(Claim::Forwarded);
        }
        Err(TryLockError::Error(error)) => return Err(error),
    }
    // Only the lease owner may remove a stale socket after a crash.
    match fs::symlink_metadata(&socket) {
        Ok(metadata) if metadata.file_type().is_socket() && metadata.uid() == uid => {
            fs::remove_file(&socket)?;
        }
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Canal de instância indisponível",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let listener = UnixListener::bind(&socket)?;
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let worker = thread::spawn(move || {
        while !stopped.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
                    let mut message = [0];
                    if stream.read_exact(&mut message).is_ok() && message == SHOW {
                        request_show();
                        let _ = stream.write_all(&ACK);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => break,
            }
        }
    });
    Ok(Claim::Owner(Lease {
        _file: file,
        socket,
        stop,
        worker: Some(worker),
    }))
}

fn forward(socket: &Path) -> io::Result<()> {
    let started = Instant::now();
    loop {
        let attempt = (|| {
            let mut stream = UnixStream::connect(socket)?;
            stream.set_read_timeout(Some(Duration::from_millis(200)))?;
            stream.set_write_timeout(Some(Duration::from_millis(200)))?;
            stream.write_all(&SHOW)?;
            let mut reply = [0];
            stream.read_exact(&mut reply)?;
            if reply != ACK {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Pedido recusado",
                ));
            }
            Ok(())
        })();
        match attempt {
            Ok(()) => return Ok(()),
            Err(error) if started.elapsed() >= Duration::from_millis(1500) => return Err(error),
            Err(_) => thread::sleep(Duration::from_millis(25)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};
    use uuid::Uuid;

    fn root() -> PathBuf {
        std::env::temp_dir().join(format!("topotp-instance-synthetic-{}", Uuid::new_v4()))
    }
    fn wait_for(mut predicate: impl FnMut() -> bool) {
        let start = Instant::now();
        while !predicate() {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
    }
    fn cleanup(root: &Path) {
        let root = fs::canonicalize(root).unwrap();
        let uid = fs::metadata(&root).unwrap().uid();
        let socket_dir = private_socket_dir(&root, uid).unwrap();
        let _ = fs::remove_dir_all(socket_dir);
        let _ = fs::remove_dir_all(root);
    }
    struct TestChild(Child);
    impl TestChild {
        fn start(root: &Path, wait_for_start: bool) -> Self {
            Self(
                Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "platform::macos::instance::tests::lease_process_child",
                        "--nocapture",
                    ])
                    .env("TOPOTP_SYNTHETIC_INSTANCE_ROOT", root)
                    .env(
                        "TOPOTP_SYNTHETIC_INSTANCE_GATE",
                        if wait_for_start { "1" } else { "0" },
                    )
                    .stdout(Stdio::null())
                    .spawn()
                    .unwrap(),
            )
        }
    }
    impl Drop for TestChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn requests_before_readiness_are_retained_and_consumed_once() {
        let requests = OpenRequests::default();
        assert!(!requests.request());
        assert!(!requests.request());
        assert!(requests.mark_ready());
        assert!(!requests.mark_ready());
        assert!(requests.request());
    }

    #[test]
    fn secondary_forwards_before_panel_readiness_and_release_preserves_lock_file() {
        let root = root();
        let requests = Arc::new(OpenRequests::default());
        let pending = requests.clone();
        let Claim::Owner(owner) = claim(&root, move || {
            pending.request();
        })
        .unwrap() else {
            panic!("first process must own lease");
        };
        let inode = fs::metadata(root.join("instance.lock")).unwrap().ino();
        assert!(matches!(claim(&root, || {}).unwrap(), Claim::Forwarded));
        assert!(requests.mark_ready());
        drop(owner);
        assert_eq!(
            fs::metadata(root.join("instance.lock")).unwrap().ino(),
            inode
        );
        let Claim::Owner(owner) = claim(&root, || {}).unwrap() else {
            panic!("released lease must be reusable");
        };
        drop(owner);
        cleanup(&root);
    }

    #[test]
    fn lease_process_child() {
        let Some(root) = std::env::var_os("TOPOTP_SYNTHETIC_INSTANCE_ROOT") else {
            return;
        };
        let root = PathBuf::from(root);
        if std::env::var("TOPOTP_SYNTHETIC_INSTANCE_GATE").as_deref() == Ok("1") {
            fs::write(
                root.join(format!("waiting-{}", std::process::id())),
                b"waiting",
            )
            .unwrap();
            wait_for(|| root.join("start").exists());
        }
        let requested = root.join("requested");
        let ownership = claim(&root, move || {
            fs::write(&requested, b"show").unwrap();
        })
        .unwrap();
        let Claim::Owner(_owner) = ownership else {
            return;
        };
        fs::write(root.join(format!("owner-{}", std::process::id())), b"owner").unwrap();
        fs::write(root.join("ready"), b"ready").unwrap();
        loop {
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn process_ownership_prevents_a_second_writer_and_crash_releases_lease() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        let mut child = TestChild::start(&root, false);
        wait_for(|| root.join("ready").exists());
        assert!(matches!(claim(&root, || {}).unwrap(), Claim::Forwarded));
        wait_for(|| root.join("requested").exists());
        child.0.kill().unwrap();
        child.0.wait().unwrap();
        let Claim::Owner(owner) = claim(&root, || {}).unwrap() else {
            panic!("crash must release kernel lease");
        };
        drop(owner);
        cleanup(&root);
    }

    #[test]
    fn simultaneous_processes_create_one_owner_and_forward_the_other_request() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        let mut first = TestChild::start(&root, true);
        let mut second = TestChild::start(&root, true);
        wait_for(|| {
            fs::read_dir(&root)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("waiting-"))
                .count()
                == 2
        });
        fs::write(root.join("start"), b"start").unwrap();
        wait_for(|| root.join("ready").exists() && root.join("requested").exists());
        wait_for(|| {
            first.0.try_wait().unwrap().is_some() || second.0.try_wait().unwrap().is_some()
        });
        assert_eq!(
            fs::read_dir(&root)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("owner-"))
                .count(),
            1
        );
        for child in [&mut first, &mut second] {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success());
            }
        }
        drop(first);
        drop(second);
        cleanup(&root);
    }
}
