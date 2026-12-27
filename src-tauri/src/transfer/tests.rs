use super::*;
use std::{fs, path::Path};

fn queue() -> Arc<Queue> {
    Queue::new(Arc::new(|_| Box::pin(async { None })))
}
fn pick(p: &Path, dir: bool) -> Pick {
    Pick { path: p.to_str().unwrap().into(), name: p.file_name().unwrap().to_str().unwrap().into(), dir, to: None }
}
async fn settle(q: &Arc<Queue>) -> BTreeMap<u64, Item> {
    for _ in 0..600 {
        {
            let i = q.inner.lock().unwrap();
            // A finished file leaves `active` a moment before it is marked as done
            let marked = i.items.values().all(|i| i.state != State::Active);
            if marked && i.active.is_empty() && i.waiting.is_empty() {
                return i.items.clone();
            }
        }
        tokio::time::sleep(Duration::from_millis(20)).await
    }
    panic!("still busy")
}
fn noise(n: usize) -> Vec<u8> {
    (0..n as u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect()
}
fn age(p: &Path, secs: u64) {
    fs::File::options()
        .write(true)
        .open(p)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn copies_folders_and_keeps_times() {
    let d = tempfile::tempdir().unwrap();
    let (src, to) = (d.path().join("src"), d.path().join("to"));
    fs::create_dir_all(src.join("a/empty")).unwrap();
    fs::create_dir(&to).unwrap();
    for i in 0..30 {
        fs::write(src.join(format!("a/{i}.bin")), noise(i * 20_011)).unwrap()
    }
    age(&src.join("a/3.bin"), 1_600_000_000);
    let q = queue();
    assert_eq!(q.add("", "", vec![pick(&src, true)], to.to_str().unwrap(), Rule::Ask).await.unwrap(), 30);
    assert!(settle(&q).await.values().all(|i| i.state == State::Done && i.done == i.size));
    for i in 0..30 {
        assert!(fs::read(to.join(format!("src/a/{i}.bin"))).unwrap() == noise(i * 20_011))
    }
    assert!(to.join("src/a/empty").is_dir());
    assert_eq!(fs::read_dir(to.join("src/a")).unwrap().count(), 31); // no .part left
    let t = fs::metadata(to.join("src/a/3.bin")).unwrap().modified();
    assert_eq!(crate::files::secs(t), 1_600_000_000);
    assert!(q.add("", "", vec![pick(&src, true)], src.join("a").to_str().unwrap(), Rule::Ask).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn existing_files_follow_the_answer() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("a.tar.gz");
    fs::write(&f, "new text").unwrap();
    let there = to.join("a.tar.gz");
    let q = queue();
    for (rule, old, time, want) in [
        (Rule::Replace, "old", 1, "new text"),
        (Rule::Skip, "old", 1, "old"),
        (Rule::Newer, "old", 1, "new text"),
        (Rule::Newer, "old", 4_000_000_000, "old"),
        (Rule::Resume, "new", 1, "new text"),
        (Rule::Resume, "longer than the source", 1, "longer than the source"),
        (Rule::Rename, "old", 1, "old"),
    ] {
        fs::write(&there, old).unwrap();
        age(&there, time);
        q.add("", "", vec![pick(&f, false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
        let id = *q.inner.lock().unwrap().items.last_key_value().unwrap().0;
        assert_eq!(settle(&q).await[&id].state, State::Asking);
        q.resolve(&[id], rule);
        settle(&q).await;
        assert_eq!(fs::read_to_string(&there).unwrap(), want, "{rule:?}");
    }
    assert_eq!(fs::read_to_string(to.join("a (1).tar.gz")).unwrap(), "new text");
}

#[tokio::test(flavor = "multi_thread")]
async fn stops_and_continues() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("big.bin");
    let data = noise(24_000_000);
    fs::write(&f, &data).unwrap();
    let q = queue();
    q.configure(3, 20_000_000, true);
    q.add("", "", vec![pick(&f, false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    q.pause(true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    q.changes();
    let i = q.inner.lock().unwrap().items.values().next().unwrap().clone();
    assert!(i.state == State::Waiting && i.done > 4_000_000 && i.done < 20_000_000, "{i:?}");
    assert!(!to.join("big.bin").exists() && to.join(format!("big.bin.{}.devqn.part", i.id)).exists());
    q.configure(3, 0, true);
    q.pause(false);
    assert_eq!(settle(&q).await[&i.id].state, State::Done);
    assert!(fs::read(to.join("big.bin")).unwrap() == data);

    // Removing an unfinished download deletes its partial file
    fs::remove_file(to.join("big.bin")).unwrap();
    q.configure(3, 10_000_000, true);
    q.add("", "", vec![pick(&f, false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let id = *q.inner.lock().unwrap().active.keys().next().unwrap();
    q.remove(&[id]).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(fs::read_dir(&to).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn compares_folders() {
    let d = tempfile::tempdir().unwrap();
    let (x, y) = (d.path().join("x"), d.path().join("y"));
    for p in ["x/same", "x/only", "y/same", "y/old"] {
        fs::create_dir_all(d.path().join(p)).unwrap()
    }
    for (p, text, t) in [
        ("x/a", "1", 100),
        ("y/a", "1", 100),
        ("x/same/b", "2", 200),
        ("y/same/b", "1", 100),
        ("x/same/c", "22", 100),
        ("y/same/c", "1", 100),
        ("y/same/z", "1", 100),
    ] {
        fs::write(d.path().join(p), text).unwrap();
        age(&d.path().join(p), t)
    }
    let stop = CancellationToken::new();
    let r = compare(&Fs::Local, x.to_str().unwrap(), &Fs::Local, y.to_str().unwrap(), &stop);
    let r: Vec<_> = r.await.unwrap().into_iter().map(|c| (c.kind, c.name)).collect();
    let want = [("new", "only"), ("changed", "same/b"), ("changed", "same/c"), ("extra", "old"), ("extra", "same/z")];
    assert_eq!(r, want.map(|(a, b)| (a, b.to_string())));
}

#[test]
fn numbers_names() {
    for (a, b) in [("a.tar.gz", "a (1).tar.gz"), ("a", "a (1)"), (".env", ".env (1)"), ("é.txt", "é (1).txt")] {
        assert_eq!(numbered(a, 1), b)
    }
}

/// Items of a paused queue, to run them step by step.
async fn items(f: &Path, to: &Path) -> Vec<Item> {
    let q = queue();
    q.pause(true);
    q.add("", "", vec![pick(f, false)], to.to_str().unwrap(), Rule::Replace).await.unwrap();
    q.inner.lock().unwrap().items.values().cloned().collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn never_continues_a_file_it_did_not_write() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    let new = noise(5 << 20);
    fs::write(&f, &new).unwrap();
    let mut i = items(&f, &to).await.remove(0);
    // Something old lies where we are going to write
    fs::write(part(&i), vec![7; 4 << 20]).unwrap();
    // The first attempt breaks off before it has written anything
    let stop = CancellationToken::new();
    stop.cancel();
    let p = Progress { stop, ..Progress::silent() };
    assert!(run(&Fs::Local, &Fs::Local, &mut i, &p, true, None, &|_| true).await.is_err());
    run(&Fs::Local, &Fs::Local, &mut i, &Progress::silent(), true, None, &|_| true).await.unwrap();
    assert!(fs::read(to.join("f")).unwrap() == new);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_source_that_cannot_be_read_leaves_the_target_alone() {
    let d = tempfile::tempdir().unwrap();
    let (gone, f) = (d.path().join("gone"), d.path().join("f"));
    fs::write(&f, "precious").unwrap();
    // One cannot be opened, the other opens but cannot be read
    for bad in [&gone, &d.path().to_path_buf()] {
        let (bad, f) = (bad.to_str().unwrap(), f.to_str().unwrap());
        assert!(copy(&Fs::Local, bad, &Fs::Local, f, 0, &Progress::silent()).await.is_err());
        assert_eq!(fs::read_to_string(f).unwrap(), "precious");
    }
    // An empty file is not an error
    fs::write(&gone, "").unwrap();
    copy(&Fs::Local, gone.to_str().unwrap(), &Fs::Local, f.to_str().unwrap(), 0, &Progress::silent()).await.unwrap();
    assert_eq!(fs::read_to_string(&f).unwrap(), "");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_link_at_the_source_protects_its_name() {
    let d = tempfile::tempdir().unwrap();
    let (x, y) = (d.path().join("x"), d.path().join("y"));
    fs::create_dir_all(y.join("data")).unwrap();
    fs::create_dir(&x).unwrap();
    std::os::unix::fs::symlink(d.path(), x.join("data")).unwrap();
    fs::write(y.join("extra"), "").unwrap();
    let stop = CancellationToken::new();
    let r = compare(&Fs::Local, x.to_str().unwrap(), &Fs::Local, y.to_str().unwrap(), &stop);
    let r: Vec<_> = r.await.unwrap().into_iter().map(|c| c.name).collect();
    assert_eq!(r, ["extra"]);
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn names_that_become_the_same_stay_two_files() {
    let d = tempfile::tempdir().unwrap();
    let (src, to) = (d.path().join("src"), d.path().join("to"));
    fs::create_dir(&src).unwrap();
    fs::create_dir(&to).unwrap();
    for (n, text) in [("a:b.txt", "1"), ("a_b.txt", "2"), ("a?b.txt", "3")] {
        fs::write(src.join(n), text).unwrap()
    }
    let q = queue();
    q.add("", "", vec![pick(&src, true)], to.to_str().unwrap(), Rule::Replace).await.unwrap();
    assert!(settle(&q).await.values().all(|i| i.state == State::Done));
    let mut all: Vec<_> =
        fs::read_dir(to.join("src")).unwrap().map(|e| fs::read_to_string(e.unwrap().path()).unwrap()).collect();
    all.sort();
    assert_eq!(all, ["1", "2", "3"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_transfers_never_share_a_target() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    for x in ["web1", "web2", "to"] {
        fs::create_dir(d.path().join(x)).unwrap()
    }
    let (a, b) = (d.path().join("web1/access.log"), d.path().join("web2/access.log"));
    fs::write(&a, vec![b'A'; 6_000_000]).unwrap();
    fs::write(&b, vec![b'B'; 5_000_000]).unwrap();
    let q = queue();
    q.configure(3, 8_000_000, true);
    let to_dir = to.to_str().unwrap();
    q.add("", "", vec![pick(&a, false)], to_dir, Rule::Ask).await.unwrap();
    // The first one has not arrived, but it is known, so this asks
    q.add("", "", vec![pick(&b, false)], to_dir, Rule::Ask).await.unwrap();
    let id = *q.inner.lock().unwrap().items.last_key_value().unwrap().0;
    assert_eq!(q.inner.lock().unwrap().items[&id].state, State::Asking);
    q.resolve(&[id], Rule::Replace);
    assert_eq!(q.inner.lock().unwrap().active.len(), 1);
    assert!(settle(&q).await.values().all(|i| i.state == State::Done));
    assert!(fs::read(to.join("access.log")).unwrap() == vec![b'B'; 5_000_000]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_source_that_changed_starts_over() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    fs::write(&f, vec![b'1'; 8 << 20]).unwrap();
    fs::write(to.join("f"), vec![b'1'; 3 << 20]).unwrap();
    let mut i = items(&f, &to).await.remove(0);
    assert_eq!(decide(&mut i, Rule::Resume), State::Waiting);
    let stop = CancellationToken::new();
    let (s, first) = (stop.clone(), AtomicU64::new(u64::MAX));
    let report = |n| {
        first.fetch_min(n, Ordering::Relaxed);
        if n >= 6 << 20 {
            s.cancel()
        }
    };
    let p = Progress { report: &report, stop, limit: None };
    assert!(run(&Fs::Local, &Fs::Local, &mut i, &p, true, None, &|_| true).await.is_err());
    assert_eq!(first.load(Ordering::Relaxed), 1 << 20); // the user's part was continued
    fs::write(&f, vec![b'2'; 9 << 20]).unwrap();
    run(&Fs::Local, &Fs::Local, &mut i, &Progress::silent(), true, None, &|_| true).await.unwrap();
    assert!(fs::read(to.join("f")).unwrap() == vec![b'2'; 9 << 20]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_tells_whether_everything_arrived() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    fs::write(&a, "1").unwrap();
    fs::write(&b, "1").unwrap();
    let q = queue();
    let add = async |f: &Path| {
        let n = q.new_batch();
        q.add_as("", "", vec![pick(f, false)], to.to_str().unwrap(), Rule::Replace, Action::Upload, n).await.unwrap();
        n
    };
    let n = add(&a).await;
    assert!(q.arrived(n).await);
    q.pause(true);
    let n = add(&b).await;
    fs::remove_file(&b).unwrap();
    q.pause(false);
    assert!(!q.arrived(n).await);
    // Taking it off the list does not make it arrive
    let id = *q.inner.lock().unwrap().items.last_key_value().unwrap().0;
    q.remove(&[id]).await;
    assert!(!q.arrived(n).await);
}

#[cfg(unix)]
#[tokio::test]
async fn knows_one_file_under_two_paths() {
    let d = tempfile::tempdir().unwrap();
    let p = |s: &str| d.path().join(s).to_str().unwrap().to_string();
    for x in ["real", "other"] {
        fs::create_dir(p(x)).unwrap();
        fs::write(p(&format!("{x}/f")), x).unwrap()
    }
    std::os::unix::fs::symlink(p("real"), p("link")).unwrap();
    std::os::unix::fs::symlink(p("real/f"), p("g")).unwrap();
    let (l, stop) = (Fs::Local, CancellationToken::new());
    assert!(one_file(&l, &p("real/f"), &l, &p("link/f"), false, None, &stop).await.unwrap());
    assert!(!one_file(&l, &p("real/f"), &l, &p("other/f"), false, None, &stop).await.unwrap());
    assert!(one_file(&l, &p("real/f"), &l, &p("g"), false, Some(4), &stop).await.unwrap());
    assert_eq!(fs::read_dir(p("real")).unwrap().count(), 1); // nothing is left behind
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_over_an_existing_file_asks_like_an_upload() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    fs::write(&f, "new").unwrap();
    // This computer plays the server
    let q = Queue::new(Arc::new(|_| Box::pin(async { Some(Fs::Local) })));
    for (from, target) in [("s", ""), ("", "s")] {
        for (rule, want, copy) in
            [(Rule::Skip, "old", false), (Rule::Rename, "old", true), (Rule::Replace, "new", false)]
        {
            fs::write(to.join("f"), "old").unwrap();
            let _ = fs::remove_file(to.join("f (1)"));
            q.add(from, target, vec![pick(&f, false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
            let id = *q.inner.lock().unwrap().items.last_key_value().unwrap().0;
            assert_eq!(settle(&q).await[&id].state, State::Asking);
            assert_eq!(fs::read_to_string(to.join("f")).unwrap(), "old");
            q.resolve(&[id], rule);
            settle(&q).await;
            assert_eq!(fs::read_to_string(to.join("f")).unwrap(), want, "{rule:?}");
            assert_eq!(to.join("f (1)").exists(), copy, "{rule:?}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_number_is_not_one_that_is_on_its_way() {
    let d = tempfile::tempdir().unwrap();
    let (src, to) = (d.path().join("src"), d.path().join("to"));
    fs::create_dir(&src).unwrap();
    fs::create_dir(&to).unwrap();
    fs::write(src.join("a.txt"), vec![b'A'; 6_000_000]).unwrap();
    fs::write(src.join("a (1).txt"), vec![b'B'; 5_000_000]).unwrap();
    fs::write(to.join("a.txt"), "here before").unwrap();
    // This computer plays the server
    let q = Queue::new(Arc::new(|_| Box::pin(async { Some(Fs::Local) })));
    q.configure(3, 20_000_000, true);
    let picks = vec![pick(&src.join("a.txt"), false), pick(&src.join("a (1).txt"), false)];
    q.add("s", "", picks, to.to_str().unwrap(), Rule::Rename).await.unwrap();
    assert!(settle(&q).await.values().all(|i| i.state == State::Done));
    assert_eq!(fs::read_to_string(to.join("a.txt")).unwrap(), "here before");
    // Who gets which number depends on who is first. Nobody is lost, and nothing is mixed
    let mut sizes: Vec<_> = fs::read_dir(&to).unwrap().map(|e| fs::read(e.unwrap().path()).unwrap()).collect();
    sizes.sort_by_key(Vec::len);
    assert_eq!(sizes.len(), 3);
    assert!(sizes[1] == vec![b'B'; 5_000_000] && sizes[2] == vec![b'A'; 6_000_000]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_number_given_out_early_does_not_cost_a_later_file() {
    for round in 0..30 {
        let d = tempfile::tempdir().unwrap();
        let (src, to) = (d.path().join("src"), d.path().join("to"));
        fs::create_dir(&src).unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(src.join("a.txt"), "A").unwrap();
        fs::write(src.join("a (1).txt"), "B").unwrap();
        fs::write(to.join("a.txt"), "before").unwrap();
        let q = Queue::new(Arc::new(|_| Box::pin(async { Some(Fs::Local) })));
        // Enough in between for the first one to finish before the last one is added
        let mut picks = vec![pick(&src.join("a.txt"), false)];
        for i in 0..round {
            fs::write(src.join(format!("{i}")), "x").unwrap();
            picks.push(pick(&src.join(format!("{i}")), false));
        }
        picks.push(pick(&src.join("a (1).txt"), false));
        q.add("s", "", picks, to.to_str().unwrap(), Rule::Rename).await.unwrap();
        assert!(settle(&q).await.values().all(|i| i.state == State::Done));
        let all: String =
            fs::read_dir(&to).unwrap().map(|e| fs::read_to_string(e.unwrap().path()).unwrap()).collect::<String>();
        for x in ["A", "B", "before"] {
            assert!(all.contains(x), "{x} is gone in round {round}")
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_never_replaces_what_came_since() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    fs::write(&f, "mine").unwrap();
    // Nothing was there when it was added, or before it was started again
    let mut i = items(&f, &to).await.remove(0);
    fs::write(to.join("f"), "from another download").unwrap();
    run(&Fs::Local, &Fs::Local, &mut i, &Progress::silent(), true, None, &|_| true).await.unwrap();
    assert_eq!(fs::read_to_string(to.join("f")).unwrap(), "from another download");
    assert_eq!(fs::read_to_string(to.join("f (1)")).unwrap(), "mine");
}

/// Waits until the partial file of a download has `n` bytes.
async fn grown(p: &Path, id: u64, n: u64) {
    let p = format!("{}.{id}.devqn.part", p.display());
    for _ in 0..1000 {
        if fs::metadata(&p).is_ok_and(|m| m.len() >= n) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await
    }
    panic!("{p} does not grow")
}

#[tokio::test(flavor = "multi_thread")]
async fn starting_a_skipped_file_asks_again() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    fs::write(&f, "new").unwrap();
    fs::write(to.join("f"), "old").unwrap();
    let q = queue();
    q.add("", "", vec![pick(&f, false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
    let id = *settle(&q).await.keys().next().unwrap();
    q.resolve(&[id], Rule::Skip);
    q.start(&[id]);
    assert_eq!(settle(&q).await[&id].state, State::Asking);
    // Closing the question stops the file
    q.stop(&[id]);
    q.start(&[id]);
    assert_eq!(settle(&q).await[&id].state, State::Asking);
    assert_eq!(fs::read_to_string(to.join("f")).unwrap(), "old");
    q.resolve(&[id], Rule::Replace);
    settle(&q).await;
    assert_eq!(fs::read_to_string(to.join("f")).unwrap(), "new");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_file_never_continues_in_the_data_of_another() {
    let d = tempfile::tempdir().unwrap();
    let (one, two, to) = (d.path().join("1"), d.path().join("2"), d.path().join("to"));
    for p in [&one, &two, &to] {
        fs::create_dir(p).unwrap()
    }
    fs::write(one.join("f"), vec![b'1'; 12 << 20]).unwrap();
    fs::write(two.join("f"), vec![b'2'; 12 << 20]).unwrap();
    let q = queue();
    q.configure(3, 8 << 20, true);
    let mut ids = vec![];
    for (dir, n) in [(&one, 7 << 20), (&two, 4 << 20)] {
        q.add("", "", vec![pick(&dir.join("f"), false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
        let id = *q.inner.lock().unwrap().items.last_key_value().unwrap().0;
        grown(&to.join("f"), id, n).await;
        q.stop(&[id]);
        settle(&q).await;
        ids.push(id);
    }
    q.configure(3, 0, true);
    q.start(&ids[..1]);
    assert_eq!(settle(&q).await[&ids[0]].state, State::Done);
    assert!(fs::read(to.join("f")).unwrap() == vec![b'1'; 12 << 20]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_appears_during_a_download_is_kept() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    fs::write(&f, vec![b'1'; 4 << 20]).unwrap();
    let q = queue();
    q.configure(1, 4 << 20, true);
    q.add("", "", vec![pick(&f, false)], to.to_str().unwrap(), Rule::Ask).await.unwrap();
    let id = *q.inner.lock().unwrap().items.keys().next().unwrap();
    grown(&to.join("f"), id, 1).await;
    fs::write(to.join("f"), "mine").unwrap();
    assert!(settle(&q).await.values().all(|i| i.state == State::Done));
    assert_eq!(fs::read_to_string(to.join("f")).unwrap(), "mine");
    assert_eq!(fs::metadata(to.join("f (1)")).unwrap().len(), 4 << 20);
}

#[tokio::test(flavor = "multi_thread")]
async fn keeping_both_never_replaces_what_came_since() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("to");
    fs::create_dir(&to).unwrap();
    let f = d.path().join("f");
    fs::write(&f, vec![b'1'; 4 << 20]).unwrap();
    fs::write(to.join("f"), "before").unwrap();
    let q = queue();
    q.configure(1, 4 << 20, true);
    q.add("", "", vec![pick(&f, false)], to.to_str().unwrap(), Rule::Rename).await.unwrap();
    let id = *q.inner.lock().unwrap().items.keys().next().unwrap();
    grown(&to.join("f (1)"), id, 1).await;
    fs::write(to.join("f (1)"), "mine").unwrap();
    // Stopping and starting must not forget it either
    q.stop(&[id]);
    settle(&q).await;
    q.start(&[id]);
    assert_eq!(settle(&q).await[&id].state, State::Done);
    assert_eq!(fs::read_to_string(to.join("f")).unwrap(), "before");
    assert_eq!(fs::read_to_string(to.join("f (1)")).unwrap(), "mine");
    assert_eq!(fs::metadata(to.join("f (1) (1)")).unwrap().len(), 4 << 20);
    assert_eq!(fs::read_dir(&to).unwrap().count(), 3); // no partial file is left
}
