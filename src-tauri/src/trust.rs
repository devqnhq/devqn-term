//! SSH host keys and RDP or FTPS certificates the user trusts.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Trust {
    Known,
    New,
    Changed,
}

pub struct TrustStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl TrustStore {
    pub fn new(dir: &Path) -> Self {
        Self { path: dir.join("trusted.json"), lock: Mutex::new(()) }
    }

    fn read(&self) -> anyhow::Result<BTreeMap<String, String>> {
        if !self.path.exists() {
            return Ok(BTreeMap::new());
        }
        Ok(serde_json::from_slice(&fs::read(&self.path)?)?)
    }

    /// `who` looks like "ssh host:port" or "rdp host:port via jump:port".
    pub fn check(&self, who: &str, print: &str) -> anyhow::Result<Trust> {
        let _g = self.lock.lock().unwrap();
        let who = who.to_lowercase();
        let mut all = self.read()?;
        // Older versions did not write down the jump host. The same key is the same server, another key says nothing:
        // it may belong to a computer with this address in another network
        if !all.contains_key(&who)
            && let Some((plain, _)) = who.split_once(" via ")
            && all.get(plain).is_some_and(|p| p == print)
        {
            all.insert(who, print.into());
            self.write(&all)?;
            return Ok(Trust::Known);
        }
        Ok(match all.get(&who) {
            None => Trust::New,
            Some(p) if p == print => Trust::Known,
            Some(_) => Trust::Changed,
        })
    }

    pub fn trust(&self, who: &str, print: &str) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.read()?;
        all.insert(who.to_lowercase(), print.into());
        self.write(&all)
    }
    fn write(&self, all: &BTreeMap<String, String>) -> anyhow::Result<()> {
        Ok(crate::store::write_atomic(&self.path, &serde_json::to_vec_pretty(all)?)?)
    }
}

#[test]
fn detects_changed_key() {
    let d = tempfile::tempdir().unwrap();
    let t = TrustStore::new(d.path());
    assert_eq!(t.check("ssh H:22", "a").unwrap(), Trust::New);
    t.trust("ssh H:22", "a").unwrap();
    assert_eq!(t.check("ssh h:22", "a").unwrap(), Trust::Known);
    assert_eq!(t.check("ssh h:22", "b").unwrap(), Trust::Changed);
    assert_eq!(t.check("rdp h:22", "b").unwrap(), Trust::New);
}

#[test]
fn an_address_behind_another_jump_host_is_another_server() {
    let d = tempfile::tempdir().unwrap();
    let t = TrustStore::new(d.path());
    t.trust("ssh h:22", "a").unwrap();
    assert_eq!(t.check("ssh h:22 via one:22", "b").unwrap(), Trust::New);
    // Trusted before jump hosts were written down
    assert_eq!(t.check("ssh h:22 via one:22", "a").unwrap(), Trust::Known);
    assert_eq!(t.check("ssh h:22 via one:22", "b").unwrap(), Trust::Changed);
    assert_eq!(t.check("ssh h:22 via two:22", "b").unwrap(), Trust::New);
}
