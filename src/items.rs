//! The player's own list of items, for the blacklist and whitelist modes. It is kept one
//! item id per line in `config/inventory_dynamics/items.txt`.
use mod_api::{ClientHost, ConfigPath};
use std::sync::Mutex;

const FILE: &str = "inventory_dynamics/items.txt";

/// `None` until the file is first read.
static LIST: Mutex<Option<Vec<String>>> = Mutex::new(None);

fn with<R>(host: &dyn ClientHost, f: impl FnOnce(&mut Vec<String>) -> R) -> Option<R> {
    let mut guard = LIST.lock().ok()?;
    let list = guard.get_or_insert_with(|| {
        let text = ConfigPath::new(FILE).ok().and_then(|p| host.config_files().read(&p).ok());
        let text = String::from_utf8(text.unwrap_or_default()).unwrap_or_default();
        text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect()
    });
    Some(f(list))
}

fn save(host: &dyn ClientHost, list: &[String]) {
    if let Ok(path) = ConfigPath::new(FILE) {
        // A failed write only means the list is not kept for the next start.
        let _ = host.config_files().write(&path, list.join("\n").as_bytes());
    }
}

pub fn all(host: &dyn ClientHost) -> Vec<String> {
    with(host, |list| list.clone()).unwrap_or_default()
}

/// Adds `item` to the list, or takes it off. True when it is on the list now.
pub fn toggle(host: &dyn ClientHost, item: &str) -> bool {
    with(host, |list| {
        let on = match list.iter().position(|i| i == item) {
            Some(i) => {
                list.remove(i);
                false
            }
            None => {
                list.push(item.to_owned());
                true
            }
        };
        save(host, list);
        on
    })
    .unwrap_or(false)
}

/// Whether particles may come from `item` in list mode 0 (off), 1 (blacklist), 2 (whitelist).
pub fn allows(host: &dyn ClientHost, mode: usize, item: &str) -> bool {
    if mode == 0 {
        return true;
    }
    let listed = with(host, |list| list.iter().any(|i| i == item)).unwrap_or(false);
    (mode == 2) == listed
}
