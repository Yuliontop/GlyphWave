use super::Payload;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 25_000_000;
const DAY: u64 = 86400;
#[derive(Serialize, Deserialize)]
struct Entry {
    key: String,
    stored: u64,
    payload: Option<Payload>,
}

fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub struct Cache(pub PathBuf);
impl Cache {
    pub fn system() -> Option<Self> {
        directories::ProjectDirs::from("app", "", "Glyphwave")
            .map(|dirs| Self(dirs.cache_dir().join("lyrics")))
    }
    pub(super) fn path(&self, key: &str) -> PathBuf {
        let hash = key.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        self.0.join(format!("{hash:016x}.json"))
    }
    // An outer None is a cache miss. A cached negative result is Some(None).
    pub fn read(&self, key: &str) -> Option<Option<Payload>> {
        let path = self.path(key);
        if fs::metadata(&path).ok()?.len() > LIMIT {
            return None;
        }
        let entry: Entry = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        if entry.key != key {
            return None;
        }
        let ttl = if entry.payload.is_some() {
            30 * DAY
        } else {
            DAY
        };
        let now = epoch();
        if entry.stored > now.saturating_add(300) || now.saturating_sub(entry.stored) >= ttl {
            let _ = fs::remove_file(path);
            return None;
        }
        if let Ok(f) = fs::OpenOptions::new().write(true).open(path) {
            let _ = f.set_modified(SystemTime::now());
        }
        Some(entry.payload)
    }
    pub fn put(&self, key: String, payload: Option<Payload>) -> Result<()> {
        self.write(
            Entry {
                key,
                stored: epoch(),
                payload,
            },
            LIMIT,
        )
    }
    fn write(&self, entry: Entry, limit: u64) -> Result<()> {
        fs::create_dir_all(&self.0)?;
        let path = self.path(&entry.key);
        let bytes = serde_json::to_vec(&entry)?;
        let mut total = bytes.len() as u64;
        ensure!(total <= limit, "Entry larger than cache");
        let mut list = Vec::new();
        for f in fs::read_dir(&self.0)? {
            let f = f?;
            let p = f.path();
            if p == path || p.extension().is_none_or(|e| e != "json") || !f.file_type()?.is_file() {
                continue;
            }
            let meta = f.metadata()?;
            total += meta.len();
            list.push((meta.modified()?, meta.len(), p));
        }
        list.sort_unstable_by_key(|f| f.0);
        for (_, size, p) in list {
            if total <= limit {
                break;
            }
            fs::remove_file(p)?;
            total -= size;
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, bytes)?;
        fs::rename(temp, path)?;
        Ok(())
    }
}

#[test]
fn ttl_corruption_and_lru() {
    let cache = Cache(std::env::temp_dir().join(format!(
        "glyphwave-lyrics-{}-{}",
        std::process::id(),
        epoch()
    )));
    let entry = |k: &str, age: u64, hit: bool| Entry {
        key: k.into(),
        stored: epoch() - age,
        payload: hit.then_some(Payload::Instrumental),
    };
    for (key, age, hit, valid) in [
        ("a", DAY, true, true),
        ("b", 30 * DAY, true, false),
        ("c", DAY, false, false),
        ("d", 30, false, true),
    ] {
        cache.write(entry(key, age, hit), LIMIT).unwrap();
        let result = cache.read(key);
        assert_eq!(result.is_some(), valid);
        if valid {
            assert_eq!(result.unwrap().is_some(), hit);
        }
    }
    cache
        .write(
            Entry {
                stored: epoch() + DAY,
                ..entry("future", 0, false)
            },
            LIMIT,
        )
        .unwrap();
    assert!(cache.read("future").is_none());
    let old = cache.path("a");
    fs::OpenOptions::new()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(UNIX_EPOCH)
        .unwrap();
    let budget = fs::metadata(&old).unwrap().len() + fs::metadata(cache.path("d")).unwrap().len();
    cache.write(entry("e", 0, true), budget).unwrap();
    assert!(!old.exists() && cache.read("d").is_some());
    fs::write(cache.path("e"), b"broken").unwrap();
    assert!(cache.read("e").is_none());
    fs::remove_file(cache.path("e")).unwrap();
    fs::remove_file(cache.path("d")).unwrap();
    fs::remove_dir(cache.0).unwrap();
}
