//! FTP behind several internet lines, played by a small server: the first data connection of every transfer is cut.
use devqn_term::{
    files::{self, Fs},
    ftp::{Ftp, Login},
    trust::TrustStore,
};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

const ROW: &str = "-rw-r--r-- 1 u g 5 Jan 01 2024 hello.txt\r\n";

async fn serve(s: TcpStream) -> std::io::Result<()> {
    let (r, mut w) = s.into_split();
    let mut lines = BufReader::new(r).lines();
    let (mut data, mut dir) = (None::<TcpListener>, "/".to_string());
    w.write_all(b"220 hi\r\n").await?;
    while let Some(l) = lines.next_line().await? {
        let (cmd, arg) = l.split_once(' ').unwrap_or((&l, ""));
        let answer = match cmd.to_uppercase().as_str() {
            "USER" => "331 password".into(),
            "PASS" => "230 welcome".into(),
            "PWD" => format!("257 \"{dir}\""),
            "CWD" => {
                dir = arg.into();
                if dir == "/far" {
                    sleep(Duration::from_millis(900)).await
                }
                "250 ok".into()
            }
            "SIZE" => match arg {
                "/empty" => "213 0".into(),
                "/slow" => "213 5".into(),
                _ => "550 no".into(),
            },
            "PASV" => {
                let l = TcpListener::bind("127.0.0.1:0").await?;
                let p = l.local_addr()?.port();
                data = Some(l);
                format!("227 ok (127,0,0,1,{},{})", p >> 8, p & 255)
            }
            "RETR" | "LIST" => {
                let l = data.take().unwrap();
                let what = if cmd == "LIST" { dir.clone() } else { arg.to_string() };
                drop(l.accept().await?); // the wrong line, or an empty file
                if what == "/empty" || what == "/nothing" {
                    // Complete, and the port stays open for a while
                    w.write_all(b"150 here\r\n226 done\r\n").await?;
                    tokio::spawn(async move { (sleep(Duration::from_secs(60)).await, l) });
                    continue;
                }
                let (mut d, _) = l.accept().await?;
                let content = if cmd == "LIST" { ROW } else { "hello" };
                match what.as_str() {
                    // The answer overtakes the data
                    "/late" => {
                        w.write_all(b"150 here\r\n226 done\r\n").await?;
                        sleep(Duration::from_millis(900)).await;
                        let _ = d.write_all(content.as_bytes()).await;
                    }
                    _ => {
                        w.write_all(b"150 here\r\n").await?;
                        sleep(Duration::from_millis(900)).await;
                        let ok = d.write_all(content.as_bytes()).await.is_ok() && d.shutdown().await.is_ok();
                        w.write_all(if ok { b"226 done\r\n" } else { b"426 lost\r\n" }).await?;
                    }
                }
                continue;
            }
            "TYPE" | "NOOP" => "200 ok".into(),
            _ => "502 no".into(),
        };
        w.write_all(format!("{answer}\r\n").as_bytes()).await?;
    }
    Ok(())
}

async fn open(d: &tempfile::TempDir) -> Fs {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            tokio::spawn(serve(s));
        }
    });
    let login = Login {
        host: "127.0.0.1".into(),
        port,
        user: "u".into(),
        password: "p".into(),
        tls: false,
        via: None,
        behind: String::new(),
    };
    let f = Ftp::open(login, Arc::new(TrustStore::new(d.path())), Arc::new(|_, _, _, _| None)).await.unwrap();
    Fs::Ftp(Arc::new(tokio::sync::Mutex::new(f)))
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_empty_and_late_data_are_told_apart() {
    let d = tempfile::tempdir().unwrap();
    let f = open(&d).await;
    let wait = Duration::from_secs(20);
    assert_eq!(timeout(wait, f.read_bytes("/empty", 100)).await.unwrap().unwrap(), b"");
    assert_eq!(timeout(wait, f.read_bytes("/slow", 100)).await.unwrap().unwrap(), b"hello");
    // A folder that seems empty because its list is late would make synchronizing delete the other side
    for dir in ["/late", "/slow"] {
        let r: Vec<files::Entry> = timeout(wait, f.list_all(dir)).await.unwrap().unwrap();
        assert_eq!(r.len(), 1, "{dir}");
    }
    // Shown as empty, but never taken for certain
    assert!(timeout(wait * 2, f.list("/nothing")).await.unwrap().unwrap().is_empty());
    assert!(timeout(wait * 2, f.list_all("/nothing")).await.unwrap().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_nobody_waited_for_is_not_taken_for_the_next_one() {
    let d = tempfile::tempdir().unwrap();
    let f = open(&d).await;
    let wait = Duration::from_secs(20);
    // Stopping a search does this, and so does comparing when the other side fails
    assert!(timeout(Duration::from_millis(300), f.list("/far")).await.is_err());
    assert_eq!(timeout(wait, f.real("/b")).await.unwrap().unwrap(), "/b");
    assert!(timeout(Duration::from_millis(300), f.list("/far")).await.is_err());
    assert_eq!(timeout(wait, f.list_all("/c")).await.unwrap().unwrap()[0].path, "/c/hello.txt");
    assert!(timeout(Duration::from_millis(300), f.list("/far")).await.is_err());
    assert_eq!(timeout(wait, f.read_bytes("/slow", 100)).await.unwrap().unwrap(), b"hello");
}
