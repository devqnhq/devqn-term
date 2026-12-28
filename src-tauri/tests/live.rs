//! Tests against real servers. Each one is skipped unless its variable is set:
//! DQT_SSH, DQT_RDP and DQT_FTP (user:password@host:port), DQT_FTPS=1 for TLS, DQT_KEY (path of a private key),
//! DQT_AGENT=1 to sign in with the running SSH agent.
use devqn_term::{
    ask::{AskFn, AskKind, Reply},
    files, rdp,
    ssh::{self, Target},
    term::{Flow, TermCmd},
    trust::TrustStore,
};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio_util::sync::CancellationToken;

fn parse(var: &str) -> Option<(String, String, String, u16)> {
    let v = std::env::var(var).ok()?;
    let (cred, addr) = v.rsplit_once('@')?;
    let (u, p) = cred.split_once(':')?;
    let (h, port) = addr.split_once(':')?;
    Some((u.into(), p.into(), h.into(), port.parse().ok()?))
}
fn asker(pass: Option<String>, trust: bool, n: Arc<AtomicUsize>) -> AskFn {
    Arc::new(move |k, _, _, _| {
        n.fetch_add(1, Ordering::SeqCst);
        match k {
            AskKind::Confirm => trust.then(|| Reply { text: String::new(), save: false }),
            AskKind::Password => pass.clone().map(|text| Reply { text, save: false }),
            _ => None,
        }
    })
}
fn key(t: &(String, String, String, u16)) -> Target {
    Target {
        host: t.2.clone(),
        port: t.3,
        user: t.0.clone(),
        key_path: std::env::var("DQT_KEY").unwrap(),
        behind: String::new(),
    }
}

/// Uses the keys of the running agent (`SSH_AUTH_SOCK`) and must not ask for anything but trust.
#[tokio::test(flavor = "multi_thread")]
async fn ssh_agent_signs_in() {
    let (Some(t), Ok(_)) = (parse("DQT_SSH"), std::env::var("DQT_AGENT")) else { return };
    let d = tempfile::tempdir().unwrap();
    let to = Target { key_path: String::new(), ..key(&t) };
    let trust = Arc::new(TrustStore::new(d.path()));
    let ask = asker(None, true, Arc::new(AtomicUsize::new(0)));
    ssh::connect(&to, None, false, trust, ask, None).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn ssh_shell_sftp_and_host_key() {
    let Some(t) = parse("DQT_SSH") else { return };
    let d = tempfile::tempdir().unwrap();
    let trust = Arc::new(TrustStore::new(d.path()));
    let n = Arc::new(AtomicUsize::new(0));
    assert!(
        ssh::connect(&key(&t), None, false, trust.clone(), asker(None, false, n.clone()), None)
            .await
            .err()
            .unwrap()
            .to_string()
            .contains("not trusted")
    );
    let c = ssh::connect(&key(&t), None, false, trust.clone(), asker(None, true, n.clone()), None).await.unwrap();
    assert_eq!(n.load(Ordering::SeqCst), 2);
    // A known host must not ask again
    let _ = ssh::connect(&key(&t), None, false, trust.clone(), asker(None, false, n.clone()), None).await.unwrap();
    assert_eq!(n.load(Ordering::SeqCst), 2);

    // A lot of output, acknowledged as it arrives, without losing a byte
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let got = Arc::new(Mutex::new(Vec::new()));
    let (g, slot) = (got.clone(), Arc::new(Mutex::new(None::<Flow>)));
    let s2 = slot.clone();
    let flow = Flow::new(Arc::new(move |b: Vec<u8>| {
        let n = b.len();
        g.lock().unwrap().extend(b);
        if let Some(f) = &*s2.lock().unwrap() {
            f.ack(n)
        }
    }));
    *slot.lock().unwrap() = Some(flow.clone());
    tx.send(TermCmd::Resize(133, 41)).ok();
    tx.send(TermCmd::Data("sleep 0.3; stty size; echo tiếng-Việt; seq 1 600000 | md5sum; seq 1 600000; exit\n".into()))
        .ok();
    let ch = ssh::open_shell(&c.handle, None, "", 80, 24).await.unwrap();
    tokio::time::timeout(Duration::from_secs(60), ssh::shell(ch, rx, flow)).await.unwrap().unwrap();
    let out = String::from_utf8(got.lock().unwrap().clone()).unwrap();
    assert!(out.contains("41 133") && out.contains("tiếng-Việt"));
    assert_eq!(out.lines().filter(|l| l.trim().parse::<u32>().is_ok()).count(), 600000);

    let s = files::Fs::Sftp(Arc::new(ssh::sftp(&c.handle).await.unwrap()));
    let (src, remote, back) =
        (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let data: Vec<u8> = (0..20_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    std::fs::create_dir(src.path().join("tệp")).unwrap();
    std::fs::write(src.path().join("tệp/ảnh.bin"), &data).unwrap();
    let r = remote.path().to_str().unwrap();
    std::fs::create_dir(back.path().join("về")).unwrap();
    round_trip(&s, &src.path().join("tệp"), r, &back.path().join("về")).await;
    assert!(std::fs::read(back.path().join("về/tệp/ảnh.bin")).unwrap() == data);
    // Editing keeps the permissions
    let f = format!("{r}/a.sh");
    std::fs::write(&f, "cũ dài hơn").unwrap();
    std::process::Command::new("chmod").args(["750", &f]).status().unwrap();
    assert_eq!(s.read_text(&f).await.unwrap(), "cũ dài hơn");
    s.write_text(&f, "mới").await.unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "mới");
    assert!(std::process::Command::new("test").args(["-x", &f]).status().unwrap().success());
    // Deleting a folder does not follow symlinks
    std::process::Command::new("ln")
        .args(["-s", back.path().to_str().unwrap(), &format!("{r}/tệp/lk")])
        .status()
        .unwrap();
    s.remove(&format!("{r}/tệp"), true).await.unwrap();
    assert!(!Path::new(&format!("{r}/tệp")).exists() && back.path().join("về/tệp/ảnh.bin").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn ssh_password() {
    let Some(t) = parse("DQT_SSH") else { return };
    let d = tempfile::tempdir().unwrap();
    let trust = Arc::new(TrustStore::new(d.path()));
    let target = Target { host: t.2, port: t.3, user: t.0, key_path: String::new(), behind: String::new() };
    let n = Arc::new(AtomicUsize::new(0));
    // A wrong saved password asks again
    let c = ssh::connect(&target, Some("sai".into()), true, trust.clone(), asker(Some(t.1), true, n.clone()), None)
        .await
        .unwrap();
    assert!(c.password.is_some() && c.save.is_none());
    assert!(
        ssh::connect(&target, None, true, trust, asker(Some("sai".into()), true, n), None)
            .await
            .err()
            .unwrap()
            .to_string()
            .contains("refused")
    );
}

type Shot = (usize, usize, Vec<u8>);
/// Puts a frame on a copy of the screen, like `draw` in Screen.svelte.
fn draw(s: &mut Shot, f: &[u8]) {
    let n = |i: usize| u16::from_le_bytes([f[i * 2], f[i * 2 + 1]]) as usize;
    if (s.0, s.1) != (n(0), n(1)) {
        *s = (n(0), n(1), vec![0; n(0) * n(1) * 4])
    }
    let mut from = 8 + n(2) * 8;
    for i in 0..n(2) {
        let (x, y, w, h) = (n(4 + i * 4), n(5 + i * 4), n(6 + i * 4), n(7 + i * 4));
        for row in y..y + h {
            let a = (row * s.0 + x) * 4;
            s.2[a..a + w * 4].copy_from_slice(&f[from..from + w * 4]);
            from += w * 4
        }
    }
    assert_eq!(from, f.len());
}
fn save(s: &Shot, name: &str) {
    if let Ok(d) = std::env::var("DQT_OUT") {
        let mut b = format!("P6 {} {} 255\n", s.0, s.1).into_bytes();
        b.extend(s.2.chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
        std::fs::write(format!("{d}/{name}.ppm"), b).unwrap()
    }
}

#[test]
fn rdp_draws_types_and_resizes() {
    let Some((user, password, host, port)) = parse("DQT_RDP") else { return };
    let d = tempfile::tempdir().unwrap();
    let trust = Arc::new(TrustStore::new(d.path()));
    let screen = Arc::new(Mutex::new((0usize, 0usize, Vec::<u8>::new())));
    let (sc, log) = (screen.clone(), Arc::new(Mutex::new(vec![])));
    let l = log.clone();
    let slot = Arc::new(Mutex::new(None::<rdp::Session>));
    let s2 = slot.clone();
    let n = Arc::new(AtomicUsize::new(0));
    let s = rdp::start(
        rdp::Options {
            server: "office:3389".into(),
            host,
            port,
            user,
            password,
            width: 1024,
            height: 768,
            scale: 100,
            admin: false,
            mute: true,
        },
        trust,
        asker(None, true, n.clone()),
        Arc::new(move |f: Vec<u8>| {
            draw(&mut sc.lock().unwrap(), &f);
            if let Some(x) = &*s2.lock().unwrap() {
                x.ack()
            }
        }),
        Arc::new(move |e| {
            if !matches!(e, rdp::Event::Pointer(_)) {
                l.lock().unwrap().push(format!("{e:?}"))
            }
        }),
        None,
    )
    .unwrap();
    *slot.lock().unwrap() = Some(s.clone());
    std::thread::sleep(Duration::from_secs(12));
    save(&screen.lock().unwrap(), "rdp1");
    s.input(vec![
        rdp::Input::Button { b: 0, down: true, x: 200, y: 150 },
        rdp::Input::Button { b: 0, down: false, x: 200, y: 150 },
    ]);
    // l s Enter
    for k in [0x26, 0x1F, 0x1C] {
        s.input(vec![rdp::Input::Key { code: k, down: true }, rdp::Input::Key { code: k, down: false }]);
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(2));
    save(&screen.lock().unwrap(), "rdp2");
    for (w, h) in [(1500, 900), (1024, 700), (1920, 1080), (1301, 700)] {
        s.resize(w, h, 100);
        std::thread::sleep(Duration::from_secs(5));
        // The pointer keeps moving meanwhile, as it does when a person drags the window
        for x in 0..40 {
            s.input(vec![rdp::Input::Move { x: 100 + x * 5, y: 150 + x * 3 }]);
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    std::thread::sleep(Duration::from_secs(3));
    save(&screen.lock().unwrap(), "rdp3");
    let size = {
        let s = screen.lock().unwrap();
        (s.0, s.1)
    };
    // The certificate belongs to the server, not to the port of a tunnel that leads there
    assert_eq!(std::fs::read_to_string(d.path().join("trusted.json")).unwrap().matches("rdp office:3389").count(), 1);
    // A lost connection would have been reported before we close it
    let early = log.lock().unwrap().iter().any(|e| e.starts_with("Closed"));
    s.close();
    std::thread::sleep(Duration::from_secs(2));
    let log = log.lock().unwrap();
    eprintln!("{log:?} asked {} times, final size {size:?}", n.load(Ordering::SeqCst));
    assert!(!early);
    assert!(log.iter().any(|e| e == "Connected") && log.iter().any(|e| e.starts_with("Closed")));
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

fn size(var: &str, or: u16) -> u16 {
    std::env::var(var).map_or(or, |v| v.parse().unwrap())
}

/// Watches a server with a moving picture for DQT_WATCH seconds. The frames are counted and the last one is saved.
#[test]
fn rdp_shows_whole_frames() {
    let (Some((user, password, host, port)), Ok(secs)) = (parse("DQT_RDP"), std::env::var("DQT_WATCH")) else { return };
    let d = tempfile::tempdir().unwrap();
    rdp::log_to(d.path().to_path_buf());
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .try_init();
    let screen = Arc::new(Mutex::new((0usize, 0usize, Vec::<u8>::new())));
    let slot = Arc::new(Mutex::new(None::<rdp::Session>));
    let (sc, s2, frames) = (screen.clone(), slot.clone(), Arc::new(AtomicUsize::new(0)));
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let f2 = frames.clone();
    // Draws like the interface does: slowly, and on another thread
    std::thread::spawn(move || {
        for f in rx {
            draw(&mut sc.lock().unwrap(), &f);
            f2.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(16));
            if let Some(x) = &*s2.lock().unwrap() {
                x.ack()
            }
        }
    });
    let tx = Mutex::new(tx);
    let s = rdp::start(
        rdp::Options {
            server: format!("{host}:{port}"),
            host,
            port,
            user,
            password,
            width: size("DQT_W", 1650),
            height: size("DQT_H", 878),
            scale: 100,
            admin: false,
            mute: std::env::var("DQT_SOUND").is_err(),
        },
        Arc::new(TrustStore::new(d.path())),
        Arc::new(|_, _, _, _| {
            // A person needs time to read the question
            let ms = std::env::var("DQT_THINK").map_or(0, |v| v.parse().unwrap());
            std::thread::sleep(Duration::from_millis(ms));
            Some(Reply { text: String::new(), save: false })
        }),
        Arc::new(move |f| drop(tx.lock().unwrap().send(f))),
        Arc::new(|_| {}),
        None,
    )
    .unwrap();
    *slot.lock().unwrap() = Some(s.clone());
    std::thread::sleep(Duration::from_secs(secs.parse().unwrap()));
    save(&screen.lock().unwrap(), "watch");
    s.close();
    std::thread::sleep(Duration::from_secs(1));
    eprintln!(
        "{} frames\n{}",
        frames.load(Ordering::SeqCst),
        std::fs::read_to_string(rdp::log_path().unwrap()).unwrap()
    );
}

async fn echo_server() -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let p = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            tokio::spawn(async move {
                let (mut r, mut w) = s.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    p
}

#[tokio::test(flavor = "multi_thread")]
async fn tunnels_jump_and_commands() {
    use devqn_term::tunnel::{self, Tunnel};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };
    let Some(t) = parse("DQT_SSH") else { return };
    let d = tempfile::tempdir().unwrap();
    let trust = Arc::new(TrustStore::new(d.path()));
    let ask = || asker(None, true, Default::default());
    let a = ssh::connect(&key(&t), None, false, trust.clone(), ask(), None).await.unwrap();
    // A second session through the first one
    let b = ssh::connect(&key(&t), None, false, trust, ask(), Some(&a.handle)).await.unwrap();
    assert_eq!(ssh::exec(&b.handle, "echo $((6*7))").await.unwrap().trim(), "42");
    assert!(ssh::exec(&b.handle, ssh::STATS).await.unwrap().contains("MemTotal"));

    let echo = echo_server().await;
    let h = Arc::new(b.handle);
    let stop = CancellationToken::new();
    let ping = |mut s: TcpStream| async move {
        s.write_all(b"ping").await.unwrap();
        let mut b = [0; 4];
        s.read_exact(&mut b).await.unwrap();
        assert_eq!(&b, b"ping");
    };
    let mk = |kind: &str| Tunnel { kind: kind.into(), host: "127.0.0.1".into(), host_port: echo, ..Default::default() };

    let p = tunnel::start(h.clone(), b.back.clone(), mk("L"), stop.clone()).await.unwrap();
    ping(TcpStream::connect(("127.0.0.1", p)).await.unwrap()).await;
    let p = tunnel::start(h.clone(), b.back.clone(), mk("R"), stop.clone()).await.unwrap();
    ping(TcpStream::connect(("127.0.0.1", p)).await.unwrap()).await;
    let p = tunnel::start(h.clone(), b.back.clone(), mk("D"), stop.clone()).await.unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", p)).await.unwrap();
    s.write_all(&[5, 1, 0]).await.unwrap();
    let mut r = [0; 2];
    s.read_exact(&mut r).await.unwrap();
    assert_eq!(r, [5, 0]);
    s.write_all(&[&[5, 1, 0, 3, 9][..], b"localhost", &echo.to_be_bytes()].concat()).await.unwrap();
    let mut r = [0; 10];
    s.read_exact(&mut r).await.unwrap();
    assert_eq!(r[1], 0);
    ping(s).await;
    stop.cancel();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(TcpStream::connect(("127.0.0.1", p)).await.is_err(), "the port must close");
}

#[tokio::test(flavor = "multi_thread")]
async fn shell_folder_and_startup_command() {
    let Some(t) = parse("DQT_SSH") else { return };
    let d = tempfile::tempdir().unwrap();
    let c = ssh::connect(
        &key(&t),
        None,
        false,
        Arc::new(TrustStore::new(d.path())),
        asker(None, true, Default::default()),
        None,
    )
    .await
    .unwrap();
    let h = Arc::new(c.handle);
    let (_tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let h2 = h.clone();
    tokio::spawn(async move {
        let ch = ssh::open_shell(&h2, None, "cd /usr/share", 80, 24).await.unwrap();
        ssh::shell(ch, rx, Flow::new(Arc::new(|_| {}))).await
    });
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(ssh::exec(&h, ssh::CWD).await.unwrap().trim(), "/usr/share");
}

/// OpenSSH gives its welcome text to the first channel only. DQT_MOTD is a part of that text.
#[tokio::test(flavor = "multi_thread")]
async fn ssh_shows_the_welcome_text() {
    let (Some(t), Ok(motd)) = (parse("DQT_SSH"), std::env::var("DQT_MOTD")) else { return };
    for files_first in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let mut to = key(&t);
        to.key_path.clear();
        let trust = Arc::new(TrustStore::new(d.path()));
        let c = ssh::connect(&to, Some(t.1.clone()), false, trust, asker(None, true, Default::default()), None)
            .await
            .unwrap();
        if files_first {
            ssh::exec(&c.handle, "true").await.unwrap();
        }
        let ch = ssh::open_shell(&c.handle, None, "exit", 80, 24).await.unwrap();
        let (_tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        let flow = Flow::new(Arc::new(move |b: Vec<u8>| g.lock().unwrap().extend(b)));
        tokio::time::timeout(Duration::from_secs(10), ssh::shell(ch, rx, flow)).await.unwrap().unwrap();
        assert_eq!(String::from_utf8_lossy(&got.lock().unwrap()).contains(&motd), !files_first);
    }
}

/// Uploads a folder, copies it on the server, downloads it, and interrupts every step once.
async fn round_trip(server: &files::Fs, src: &Path, remote: &str, back: &Path) {
    use devqn_term::transfer::{Pick, Queue, Rule, State};
    let s = server.clone();
    let q = Queue::new(Arc::new(move |_| {
        let s = s.clone();
        Box::pin(async move { Some(s) })
    }));
    let name = src.file_name().unwrap().to_str().unwrap().to_string();
    let copy = files::join(remote, "copy");
    server.mkdir(&copy).await.unwrap();
    for (from, to, path, dir) in [
        ("", "s", src.to_str().unwrap().to_string(), remote),
        ("s", "s", files::join(remote, &name), &copy),
        ("s", "", files::join(&copy, &name), back.to_str().unwrap()),
    ] {
        // DQT_ONE: the server allows one connection, so it cannot copy to itself
        let one = std::env::var("DQT_ONE").is_ok();
        if one && from == to {
            continue;
        }
        let path = if one && to.is_empty() { files::join(remote, &name) } else { path };
        let t = std::time::Instant::now();
        q.configure(3, 12_000_000, true);
        q.add(from, to, vec![Pick { path, name: name.clone(), dir: true, to: None }], dir, Rule::Ask).await.unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
        q.pause(true);
        tokio::time::sleep(Duration::from_millis(200)).await;
        q.configure(3, 0, true);
        q.pause(false);
        let mut all = std::collections::HashMap::new();
        for _ in 0..400 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let Some(u) = q.changes() else { continue };
            all.extend(u.items.into_iter().map(|i| (i.id, i)));
            if all.values().all(|i| matches!(i.state, State::Done | State::Failed)) {
                break;
            }
        }
        assert!(!all.is_empty() && all.values().all(|i| i.state == State::Done), "{all:#?}");
        eprintln!("{from:?} to {to:?}: {:?}", t.elapsed());
    }
    server.remove(&copy, true).await.unwrap();
}

/// DQT_FTP=user:password@host:port, with a writable home. Set DQT_FTPS=1 for explicit TLS.
#[tokio::test(flavor = "multi_thread")]
async fn ftp_round_trip() {
    use devqn_term::ftp::{Ftp, Login};
    let Some((user, password, host, port)) = parse("DQT_FTP") else { return };
    let d = tempfile::tempdir().unwrap();
    let n = Arc::new(AtomicUsize::new(0));
    let trust = Arc::new(TrustStore::new(d.path()));
    let l =
        Login { host, port, user, password, tls: std::env::var("DQT_FTPS").is_ok(), via: None, behind: String::new() };
    let bad = Login { password: "x".into(), ..l.clone() };
    assert!(
        Ftp::open(bad, trust.clone(), asker(None, true, n.clone()))
            .await
            .err()
            .unwrap()
            .to_string()
            .contains("refused")
    );
    // Servers that allow one connection need a moment to forget the refused one
    tokio::time::sleep(Duration::from_secs(3)).await;
    let f = files::Fs::Ftp(Arc::new(tokio::sync::Mutex::new(
        Ftp::open(l.clone(), trust, asker(None, true, n.clone())).await.unwrap(),
    )));
    // DQT_AUTO: the server insists on TLS and the app has to find out by itself
    assert_eq!(n.load(Ordering::SeqCst), (l.tls || std::env::var("DQT_AUTO").is_ok()) as usize);
    let home = f.real(".").await.unwrap();
    let src = d.path().join("gốc");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    let data: Vec<u8> = (0..8_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    std::fs::write(src.join("sub/a b.bin"), &data).unwrap();
    std::fs::write(src.join("t.txt"), "chào").unwrap();
    std::fs::create_dir(d.path().join("back")).unwrap();
    round_trip(&f, &src, &home, &d.path().join("back")).await;
    let up = files::join(&home, "gốc");
    let list = f.list(&up).await.unwrap();
    assert_eq!(list.iter().map(|e| (e.name.as_str(), e.dir)).collect::<Vec<_>>(), [("sub", true), ("t.txt", false)]);
    assert_eq!(f.read_text(&format!("{up}/t.txt")).await.unwrap(), "chào");
    f.write_text(&format!("{up}/t.txt"), "mới").await.unwrap();
    f.rename(&format!("{up}/t.txt"), &format!("{up}/u.txt")).await.unwrap();
    let got = std::fs::read(d.path().join("back/gốc/sub/a b.bin")).unwrap();
    let wrong: Vec<usize> = (0..data.len()).filter(|i| got.get(*i) != data.get(*i)).collect();
    assert!(
        got.len() == data.len() && wrong.is_empty(),
        "{} of {} bytes, {} wrong from {:?} to {:?}",
        got.len(),
        data.len(),
        wrong.len(),
        wrong.first(),
        wrong.last()
    );
    assert_eq!(std::fs::read_to_string(d.path().join("back/gốc/t.txt")).unwrap(), "chào");
    f.remove(&up, true).await.unwrap();
    assert!(!f.exists(&up).await.unwrap());
}

/// DQT_FTP and DQT_SSH: every FTP connection goes through the SSH server.
#[tokio::test(flavor = "multi_thread")]
async fn ftp_through_a_jump_host() {
    use devqn_term::ftp::{Ftp, Login};
    let (Some((user, password, host, port)), Some(ssh)) = (parse("DQT_FTP"), parse("DQT_SSH")) else { return };
    if std::env::var("DQT_JUMP").is_err() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let trust = Arc::new(TrustStore::new(d.path()));
    let ask = asker(Some(ssh.1.clone()), true, Arc::default());
    let target = Target {
        host: ssh.2.clone(),
        port: ssh.3,
        user: ssh.0.clone(),
        key_path: String::new(),
        behind: String::new(),
    };
    let hop = ssh::connect(&target, Some(ssh.1.clone()), false, trust.clone(), ask.clone(), None).await.unwrap();
    let l = Login { host, port, user, password, tls: false, via: Some(Arc::new(hop.handle)), behind: String::new() };
    let f = files::Fs::Ftp(Arc::new(tokio::sync::Mutex::new(Ftp::open(l, trust, ask).await.unwrap())));
    let home = f.real(".").await.unwrap();
    let src = d.path().join("jump");
    std::fs::create_dir_all(d.path().join("back")).unwrap();
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("a.bin"), vec![7u8; 5_000_000]).unwrap();
    round_trip(&f, &src, &home, &d.path().join("back")).await;
    assert_eq!(std::fs::read(d.path().join("back/jump/a.bin")).unwrap(), vec![7u8; 5_000_000]);
    f.remove(&files::join(&home, "jump"), true).await.unwrap();
}

/// Two sessions can lead to the same server. Copying a file onto itself must not empty it.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_on_a_server_is_emptied_by_mistake() {
    use devqn_term::transfer::{Pick, Queue, Rule, State};
    let Some(t) = parse("DQT_SSH") else { return };
    let d = tempfile::tempdir().unwrap();
    let trust = Arc::new(TrustStore::new(d.path()));
    let ask = asker(Some(t.1.clone()), true, Arc::default());
    let to = Target { host: t.2.clone(), port: t.3, user: t.0.clone(), key_path: String::new(), behind: String::new() };
    let c = ssh::connect(&to, Some(t.1.clone()), false, trust.clone(), ask.clone(), None).await.unwrap();
    let one = files::Fs::Sftp(Arc::new(ssh::sftp(&c.handle).await.unwrap()));
    let two = match parse("DQT_FTP") {
        Some((user, password, host, port)) => {
            let l = devqn_term::ftp::Login { host, port, user, password, tls: false, via: None, behind: String::new() };
            files::Fs::Ftp(Arc::new(tokio::sync::Mutex::new(devqn_term::ftp::Ftp::open(l, trust, ask).await.unwrap())))
        }
        None => files::Fs::Sftp(Arc::new(ssh::sftp(&c.handle).await.unwrap())),
    };
    let home = one.real(".").await.unwrap();
    let dir = files::join(&home, "itself");
    let _ = one.remove(&dir, true).await;
    one.mkdir(&dir).await.unwrap();
    let f = files::join(&dir, "f");
    let data: Vec<u8> = (0..6_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    one.write_bytes(&f, &data).await.unwrap();

    let (a, b) = (one.clone(), two.clone());
    let q = Queue::new(Arc::new(move |t| {
        let f = if t == "one" { a.clone() } else { b.clone() };
        Box::pin(async move { Some(f) })
    }));
    for (from, to) in [("one", "two"), ("two", "one")] {
        let pick = Pick { path: f.clone(), name: "f".into(), dir: false, to: None };
        q.add(from, to, vec![pick], &dir, Rule::Replace).await.unwrap();
        let mut state = State::Waiting;
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            state = q.changes().and_then(|u| u.items.last().map(|i| i.state)).unwrap_or(state);
            if matches!(state, State::Done | State::Failed) {
                break;
            }
        }
        assert_eq!(state, State::Done);
        assert!(one.read_bytes(&f, 10_000_000).await.unwrap() == data, "{from} to {to}");
    }
    for s in [&one, &two] {
        // A source that opens but cannot be read
        let bad = d.path().to_str().unwrap();
        assert!(files::copy(&files::Fs::Local, bad, s, &f, 0, &files::Progress::silent()).await.is_err());
        assert_eq!(s.stat(&f).await.unwrap().unwrap().size, 6_000_000);
    }
    assert!(one.create(&f).await.is_err());
    assert_eq!(one.stat(&f).await.unwrap().unwrap().size, 6_000_000);
    one.create(&files::join(&dir, "g")).await.unwrap();
    two.create(&files::join(&dir, "h")).await.unwrap();
    assert_eq!(two.list(&dir).await.unwrap().len(), 3);
    one.remove(&dir, true).await.unwrap();
}

/// DQT_CASELESS=user:password@host:port of an FTP server that does not tell "A" from "a", like those on Windows.
#[tokio::test(flavor = "multi_thread")]
async fn caseless_servers_keep_their_files() {
    use devqn_term::transfer::{Pick, Queue, Rule, State, compare};
    let Some((user, password, host, port)) = parse("DQT_CASELESS") else { return };
    let d = tempfile::tempdir().unwrap();
    let l = devqn_term::ftp::Login { host, port, user, password, tls: false, via: None, behind: String::new() };
    let trust = Arc::new(TrustStore::new(d.path()));
    let ftp = devqn_term::ftp::Ftp::open(l, trust, asker(None, true, Arc::default())).await.unwrap();
    let s = files::Fs::Ftp(Arc::new(tokio::sync::Mutex::new(ftp)));
    let _ = s.remove("/ci", true).await;
    s.mkdir("/ci").await.unwrap();
    s.write_text("/ci/Report.txt", "theirs").await.unwrap();
    s.write_text("/ci/extra", "").await.unwrap();
    let here = d.path().join("here");
    std::fs::create_dir(&here).unwrap();
    std::fs::write(here.join("report.txt"), "mine is longer").unwrap();
    // The same file, so it is changed and not both new and extra
    let c = compare(&files::Fs::Local, here.to_str().unwrap(), &s, "/ci", &CancellationToken::new()).await.unwrap();
    let c: Vec<_> = c.iter().map(|c| (c.kind, c.name.as_str())).collect();
    assert_eq!(c, [("changed", "report.txt"), ("extra", "extra")]);
    // An upload asks
    let s2 = s.clone();
    let q = Queue::new(Arc::new(move |_| {
        let s = s2.clone();
        Box::pin(async move { Some(s) })
    }));
    let path = here.join("report.txt").to_str().unwrap().to_string();
    let pick = Pick { path, name: "report.txt".into(), dir: false, to: None };
    q.add("", "s", vec![pick], "/ci", Rule::Ask).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(q.changes().unwrap().items[0].state, State::Asking);
    assert_eq!(s.read_text("/ci/Report.txt").await.unwrap(), "theirs");
    // Two names that are one there stay two files, also when both are new
    let two = d.path().join("two");
    std::fs::create_dir_all(two.join("Docs")).unwrap();
    std::fs::create_dir(two.join("docs")).unwrap();
    for (n, text) in [("A.txt", "1"), ("a.txt", "2"), ("Docs/x", "3"), ("docs/X", "4")] {
        std::fs::write(two.join(n), text).unwrap()
    }
    // The server does not list this one, but it is there
    s.write_text("/ci/.env", "secret").await.unwrap();
    std::fs::write(d.path().join(".env"), "new").unwrap();
    assert!(!s.list("/ci").await.unwrap().iter().any(|e| e.name == ".env"));
    let pick = |p: &Path, dir| Pick {
        path: p.to_str().unwrap().into(),
        name: p.file_name().unwrap().to_str().unwrap().into(),
        dir,
        to: None,
    };
    q.add("", "s", vec![pick(&two, true), pick(&d.path().join(".env"), false)], "/ci", Rule::Ask).await.unwrap();
    tokio::time::sleep(Duration::from_secs(4)).await;
    let asks: Vec<_> = q.changes().unwrap().items.into_iter().filter(|i| i.state != State::Done).collect();
    assert_eq!(asks.iter().map(|i| (i.name.as_str(), i.state)).collect::<Vec<_>>(), [(".env", State::Asking)]);
    let mut all = String::new();
    for dir in ["/ci/two", "/ci/two/Docs"] {
        for e in s.list(dir).await.unwrap().iter().filter(|e| !e.dir) {
            all += &s.read_text(&e.path).await.unwrap()
        }
    }
    let mut all: Vec<char> = all.chars().collect();
    all.sort();
    assert_eq!(all, ['1', '2', '3', '4']);
    // What it does not list is not missing
    let back = d.path().join("back");
    std::fs::create_dir(&back).unwrap();
    std::fs::write(back.join(".env"), "").unwrap();
    std::fs::write(back.join("gone"), "").unwrap();
    let c = compare(&s, "/ci", &files::Fs::Local, back.to_str().unwrap(), &CancellationToken::new()).await.unwrap();
    assert_eq!(c.iter().filter(|c| c.kind == "extra").map(|c| c.name.as_str()).collect::<Vec<_>>(), ["gone"]);
    s.remove_now("/ci/.env", false).await.unwrap();
    s.remove("/ci", true).await.unwrap();
}

/// A pause in the middle of a block must not lose what is already on the server. And a large file that a link leads to
/// is not copied onto itself.
#[tokio::test(flavor = "multi_thread")]
async fn a_paused_upload_continues() {
    use devqn_term::transfer::{Pick, Queue, Rule, State};
    let Some(t) = parse("DQT_SSH") else { return };
    let d = tempfile::tempdir().unwrap();
    let to = Target { host: t.2.clone(), port: t.3, user: t.0.clone(), key_path: String::new(), behind: String::new() };
    let ask = asker(Some(t.1.clone()), true, Arc::default());
    let c = ssh::connect(&to, Some(t.1.clone()), false, Arc::new(TrustStore::new(d.path())), ask, None).await.unwrap();
    let s = files::Fs::Sftp(Arc::new(ssh::sftp(&c.handle).await.unwrap()));
    let dir = files::join(&s.real(".").await.unwrap(), "paused");
    let _ = s.remove(&dir, true).await;
    s.mkdir(&dir).await.unwrap();
    let data: Vec<u8> = (0..70_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    let f = d.path().join("big");
    std::fs::write(&f, &data).unwrap();
    let s2 = s.clone();
    let q = Queue::new(Arc::new(move |_| {
        let s = s2.clone();
        Box::pin(async move { Some(s) })
    }));
    let pick = |path: String| Pick { path, name: "big".into(), dir: false, to: None };
    q.configure(3, 20_000_000, true);
    q.add("", "s", vec![pick(f.to_str().unwrap().into())], &dir, Rule::Replace).await.unwrap();
    let last = async || {
        let mut i = None;
        for _ in 0..600 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            i = q.changes().and_then(|u| u.items.into_iter().last()).or(i);
            if i.as_ref().is_some_and(|i| i.state != State::Waiting && i.state != State::Active) {
                break;
            }
        }
        i.unwrap()
    };
    for _ in 0..3 {
        tokio::time::sleep(Duration::from_millis(700)).await;
        q.pause(true);
        tokio::time::sleep(Duration::from_millis(500)).await;
        let there = s.stat(&files::join(&dir, "big")).await.unwrap().unwrap().size;
        q.changes();
        q.pause(false);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let now = q.changes().unwrap().items[0].done;
        assert!(there > 5_000_000 && now + 2_200_000 >= there, "{there} on the server, continued at {now}");
    }
    q.configure(3, 0, true);
    assert_eq!(last().await.state, State::Done);
    let big = files::join(&dir, "big");
    assert!(s.read_bytes(&big, 80_000_000).await.unwrap() == data);

    let link = files::join(&dir, "link");
    s.mkdir(&link).await.unwrap();
    let cmd = format!("ln -s '{big}' '{link}/big'");
    let mut ch = c.handle.channel_open_session().await.unwrap();
    ch.exec(true, cmd).await.unwrap();
    while ch.wait().await.is_some() {}
    // The same tab, and two tabs that nobody knows to be one server
    for (a, b) in [("s", "s"), ("s", "other")] {
        q.add(a, b, vec![pick(files::join(&link, "big"))], &dir, Rule::Replace).await.unwrap();
        assert_eq!(last().await.state, State::Done);
        assert_eq!(s.stat(&big).await.unwrap().unwrap().size, data.len() as u64);
    }
    assert_eq!(s.list(&dir).await.unwrap().len(), 2);
    s.remove(&dir, true).await.unwrap();
}

/// An empty file is a transfer without data, which some servers answer in another order.
#[tokio::test(flavor = "multi_thread")]
async fn ftp_empty_files() {
    let Some((user, password, host, port)) = parse("DQT_FTP") else { return };
    let d = tempfile::tempdir().unwrap();
    let l = devqn_term::ftp::Login { host, port, user, password, tls: false, via: None, behind: String::new() };
    let trust = Arc::new(TrustStore::new(d.path()));
    let ftp = devqn_term::ftp::Ftp::open(l, trust, asker(None, true, Arc::default())).await.unwrap();
    let f = files::Fs::Ftp(Arc::new(tokio::sync::Mutex::new(ftp)));
    let dir = files::join(&f.real(".").await.unwrap(), "empty");
    let _ = f.remove(&dir, true).await;
    f.mkdir(&dir).await.unwrap();
    for i in 0..15 {
        let p = files::join(&dir, &format!("{i}"));
        tokio::time::timeout(Duration::from_secs(8), f.create(&p)).await.expect(&format!("hangs at {i}")).unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(8), f.read_bytes(&p, 10)).await.expect("read hangs").unwrap(),
            b""
        );
    }
    f.remove(&dir, true).await.unwrap();
}
