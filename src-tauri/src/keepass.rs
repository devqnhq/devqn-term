//! Reads passwords from a KeePass file. The file is never written.
//!
//! What opens it stays in memory until it is locked or the app ends, so that a file changed by KeePass can be read again
//! without a question.
use keepass::{
    Database, DatabaseKey, DatabaseVersion,
    db::{DatabaseOpenError, EntryId, EntryRef, GroupId, GroupRef, fields},
    error::DatabaseKeyError,
};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

/// What the page may know about an entry. Never the password.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub user: String,
    pub group: String,
}

#[derive(Default)]
pub struct KeePass {
    file: PathBuf,
    key_file: PathBuf,
    open: Option<Open>,
}
struct Open {
    key: DatabaseKey,
    stamp: Stamp,
    db: Database,
}
type Stamp = (SystemTime, u64);

fn stamp(file: &Path) -> Result<Stamp, String> {
    let read = || {
        let m = std::fs::metadata(file)?;
        Ok((m.modified()?, m.len()))
    };
    read().map_err(|e: std::io::Error| t!("Cannot read the KeePass file: {0}", e))
}

/// None if the password or the key file is wrong.
fn read(file: &Path, key: DatabaseKey) -> Result<Option<Database>, String> {
    let data = std::fs::read(file).map_err(|e| t!("Cannot read the KeePass file: {0}", e))?;
    let broken = |e: String| t!("This KeePass file cannot be opened: {0}", e);
    let version = Database::get_version(&mut &data[..]).map_err(|e| broken(e.to_string()))?;
    // Entries of KeePass 1 are not told apart by a lasting id
    if !matches!(version, DatabaseVersion::KDB3(_) | DatabaseVersion::KDB4(_)) {
        return Err(broken(t!("only the format .kdbx is supported")));
    }
    // The library panics on some damaged headers
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Database::parse(&data, key))) {
        Ok(Ok(db)) => Ok(Some(db)),
        Ok(Err(DatabaseOpenError::Key(DatabaseKeyError::IncorrectKey))) => Ok(None),
        Ok(Err(e)) => Err(broken(e.to_string())),
        Err(_) => Err(broken(t!("it is damaged"))),
    }
}

/// Every entry that is not in the recycle bin, with the path of its group.
fn walk(g: &GroupRef, bin: Option<GroupId>, path: &str, f: &mut dyn FnMut(&EntryRef, &str)) {
    g.entries().for_each(|e| f(&e, path));
    for c in g.groups().filter(|c| Some(c.id()) != bin) {
        let path = if path.is_empty() { c.name.clone() } else { format!("{path} / {}", c.name) };
        walk(&c, bin, &path, f)
    }
}

/// An entry that is not in the recycle bin.
fn entry<'a>(db: &'a Database, id: &str) -> Option<EntryRef<'a>> {
    let e = db.entry(EntryId::from_uuid(id.parse().ok()?))?;
    let bin = db.recycle_bin().map(|b| b.id());
    let mut group = Some(e.parent().id());
    while let Some(g) = group {
        if Some(g) == bin {
            return None;
        }
        group = db.group(g)?.parent().map(|p| p.id());
    }
    Some(e)
}

/// A field of an entry. It may point to the one of another entry: `{REF:P@I:<id>}`. Other kinds of references give None,
/// because sending their text to a server as a password would be wrong.
fn field(db: &Database, e: &EntryRef, name: &str, depth: u8) -> Option<String> {
    let text = e.get(name).unwrap_or_default();
    if !text.to_ascii_uppercase().contains("{REF:") {
        return Some(text.into());
    }
    let r = text.get(5..)?.strip_suffix('}')?.to_ascii_uppercase();
    let (name, id) = match r.split_once("@I:")? {
        ("P", id) => (fields::PASSWORD, id),
        ("U", id) => (fields::USERNAME, id),
        _ => return None,
    };
    if depth == 0 { None } else { field(db, &entry(db, id)?, name, depth - 1) }
}

impl KeePass {
    /// Another file has to be unlocked again.
    pub fn setup(&mut self, file: PathBuf, key_file: PathBuf) {
        if (&self.file, &self.key_file) != (&file, &key_file) {
            *self = Self { file, key_file, open: None }
        }
    }
    pub fn lock(&mut self) {
        self.open = None
    }
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
    pub fn name(&self) -> String {
        self.file.file_name().unwrap_or_default().to_string_lossy().into()
    }

    /// False if the password is wrong. Takes about a second, because KeePass files are slow to open on purpose.
    pub fn unlock(&mut self, password: &str) -> Result<bool, String> {
        let mut key = DatabaseKey::new();
        let keyed = !self.key_file.as_os_str().is_empty();
        if keyed {
            key = std::fs::File::open(&self.key_file)
                .and_then(|mut f| key.with_keyfile(&mut f))
                .map_err(|e| t!("Cannot read the key file: {0}", e))?;
        }
        // A file can have a key file and no password
        if !password.is_empty() || !keyed {
            key = key.with_password(password)
        }
        let stamp = stamp(&self.file)?;
        self.open = read(&self.file, key.clone())?.map(|db| Open { key, stamp, db });
        Ok(self.is_open())
    }

    /// The contents as they are now. None while locked, also when the password was changed by KeePass.
    fn fresh(&mut self) -> Result<Option<&Database>, String> {
        if self.file.as_os_str().is_empty() {
            return Err(t!("No KeePass file is chosen in the settings."));
        }
        if let Some(o) = &mut self.open {
            let now = stamp(&self.file)?;
            if now != o.stamp {
                match read(&self.file, o.key.clone())? {
                    Some(db) => (o.db, o.stamp) = (db, now),
                    None => self.open = None,
                }
            }
        }
        Ok(self.open.as_ref().map(|o| &o.db))
    }

    /// None while locked.
    pub fn list(&mut self) -> Result<Option<Vec<Item>>, String> {
        let Some(db) = self.fresh()? else { return Ok(None) };
        let mut all = vec![];
        walk(&db.root(), db.recycle_bin().map(|b| b.id()), "", &mut |e, path| {
            let id = e.id().uuid().simple().to_string();
            let user = field(db, e, fields::USERNAME, 5).unwrap_or_default();
            all.push(Item { title: e.get_title().unwrap_or_default().into(), user, group: path.into(), id })
        });
        all.sort_by_cached_key(|i| (i.group.to_lowercase(), i.title.to_lowercase()));
        Ok(Some(all))
    }

    /// None while locked.
    pub fn password(&mut self, id: &str) -> Result<Option<String>, String> {
        let Some(db) = self.fresh()? else { return Ok(None) };
        match entry(db, id).and_then(|e| field(db, &e, fields::PASSWORD, 5)) {
            Some(p) if !p.is_empty() => Ok(Some(p)),
            Some(_) => Err(t!("The KeePass entry of this session has no password.")),
            None => Err(t!("The KeePass entry of this session is gone, or refers to one that cannot be read.")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keepass::db::GroupMut;

    const PASS: &str = "kho thử 123";
    fn sample(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/keepass").join(name)
    }
    fn opened(file: PathBuf, key_file: PathBuf, password: &str) -> KeePass {
        let mut k = KeePass::default();
        k.setup(file, key_file);
        assert_eq!(k.unlock(password), Ok(true));
        k
    }
    fn add(g: &mut GroupMut, title: &str, password: &str) -> String {
        let mut e = g.add_entry();
        e.set_unprotected(fields::TITLE, title);
        e.set_unprotected(fields::USERNAME, format!("user of {title}"));
        e.set_protected(fields::PASSWORD, password);
        e.id().uuid().simple().to_string()
    }
    /// Fast to open, unlike a real one.
    fn empty() -> Database {
        let mut db = Database::new();
        db.config.kdf_config = keepass::config::KdfConfig::Aes { rounds: 10 };
        db
    }
    fn write(db: &Database, file: &Path, password: &str) {
        let mut out = vec![];
        db.save(&mut out, DatabaseKey::new().with_password(password)).unwrap();
        std::fs::write(file, out).unwrap();
    }

    #[test]
    fn a_file_of_keepassxc_gives_its_passwords_and_not_those_in_the_bin() {
        let mut k = opened(sample("test.kdbx"), PathBuf::new(), PASS);
        let all = k.list().unwrap().unwrap();
        let names: Vec<_> = all.iter().map(|i| (&*i.group, &*i.title, &*i.user)).collect();
        assert_eq!(names, [("Máy chủ", "màn hình", ""), ("Máy chủ", "web", "tester")]);
        assert_eq!(k.password(&all[1].id), Ok(Some("test123".into())));
        // "xóa rồi", which a session may still be tied to
        let db = &k.open.as_ref().unwrap().db;
        let gone = db.recycle_bin().unwrap().entries().next().unwrap().id().uuid().simple().to_string();
        assert!(k.password(&gone).is_err());
        k.lock();
        assert_eq!(k.password(&all[1].id), Ok(None));
        assert_eq!(k.list(), Ok(None));
    }

    #[test]
    fn a_wrong_password_or_a_missing_key_file_opens_nothing() {
        let mut k = KeePass::default();
        k.setup(sample("test.kdbx"), PathBuf::new());
        assert_eq!(k.unlock("nope"), Ok(false));
        assert_eq!(k.unlock(""), Ok(false));
        k.setup(sample("keyed.kdbx"), PathBuf::new());
        assert_eq!(k.unlock(PASS), Ok(false));
        k.setup(sample("keyed.kdbx"), sample("not there"));
        assert!(k.unlock(PASS).is_err());
        assert!(!k.is_open());
        opened(sample("keyed.kdbx"), sample("key.keyx"), PASS);
    }

    #[test]
    fn a_file_of_format_3_opens() {
        let mut k = opened(sample("kdbx3.kdbx"), PathBuf::new(), "demopass");
        assert!(!k.list().unwrap().unwrap().is_empty());
        assert_eq!(k.unlock("nope"), Ok(false));
        assert!(!k.is_open(), "a wrong password must not leave the file open");
    }

    #[test]
    fn a_damaged_file_is_an_error_and_not_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.kdbx");
        let whole = std::fs::read(sample("test.kdbx")).unwrap();
        let mut k = KeePass::default();
        k.setup(file.clone(), PathBuf::new());
        for n in [0, 5, 12, 40, 200] {
            std::fs::write(&file, &whole[..n]).unwrap();
            assert!(k.unlock(PASS).is_err(), "{n} bytes");
        }
        // A field of the header that is too short, on which the library panics
        std::fs::write(&file, [&whole[..12], &[3, 1, 0, 0, 0, 1]].concat()).unwrap();
        assert!(k.unlock(PASS).is_err());
        std::fs::write(&file, "not a KeePass file at all").unwrap();
        assert!(k.unlock(PASS).is_err());
        std::fs::remove_file(&file).unwrap();
        assert!(k.unlock(PASS).is_err());
    }

    #[test]
    fn changes_made_by_keepass_are_seen() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.kdbx");
        let mut db = empty();
        let id = add(&mut db.root_mut(), "web", "old");
        write(&db, &file, "one");
        let mut k = opened(file.clone(), PathBuf::new(), "one");
        assert_eq!(k.password(&id), Ok(Some("old".into())));

        let entry = EntryId::from_uuid(id.parse().unwrap());
        db.entry_mut(entry).unwrap().set_protected(fields::PASSWORD, "a longer new one");
        write(&db, &file, "one");
        assert_eq!(k.password(&id), Ok(Some("a longer new one".into())));

        // The master password was changed: ask again
        add(&mut db.root_mut(), "more", "x");
        write(&db, &file, "two");
        assert_eq!(k.password(&id), Ok(None));
        assert_eq!(k.unlock("two"), Ok(true));

        db.entry_mut(entry).unwrap().remove();
        write(&db, &file, "two");
        assert!(k.password(&id).is_err(), "no other entry may take its place");
        std::fs::remove_file(&file).unwrap();
        assert!(k.password(&id).is_err());
    }

    #[test]
    fn a_reference_gives_the_password_it_points_to_and_never_its_own_text() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.kdbx");
        let mut db = empty();
        let mut root = db.root_mut();
        let real = add(&mut root, "real", "secret");
        let good = add(&mut root, "good", &format!("{{REF:P@I:{}}}", real.to_uppercase()));
        let twice = add(&mut root, "twice", &format!("{{REF:P@I:{good}}}"));
        let bad =
            ["{REF:P@T:real}", "x{REF:P@I:1}", "{REF:P@I:1}", "{REF:", "é{REF:P@I:1}"].map(|p| add(&mut root, p, p));
        let none = add(&mut root, "none", "");
        let circle = add(&mut root, "circle", "x");
        db.entry_mut(EntryId::from_uuid(circle.parse().unwrap()))
            .unwrap()
            .set_protected(fields::PASSWORD, format!("{{REF:P@I:{circle}}}"));
        write(&db, &file, "one");
        let mut k = opened(file, PathBuf::new(), "one");
        for id in [&real, &good, &twice] {
            assert_eq!(k.password(id), Ok(Some("secret".into())));
        }
        for id in bad.iter().chain([&none, &circle]) {
            assert!(k.password(id).is_err());
        }
    }

    #[test]
    fn another_file_has_to_be_unlocked_again() {
        let mut k = opened(sample("kdbx3.kdbx"), PathBuf::new(), "demopass");
        k.setup(sample("kdbx3.kdbx"), PathBuf::new());
        assert!(k.is_open());
        k.setup(sample("test.kdbx"), PathBuf::new());
        assert!(!k.is_open());
        k.setup(PathBuf::new(), PathBuf::new());
        assert!(k.list().is_err());
    }
}
