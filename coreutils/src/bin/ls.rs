use chrono::{DateTime, Local};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::Metadata;
use std::fs::{self, read_dir, symlink_metadata};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::time::{Duration, SystemTime};

fn main() -> io::Result<()> {
    let arg_iter = std::env::args_os().skip(1);
    let mut dir_path: Option<OsString> = None;
    let mut all = false;
    let mut long = false;

    for arg in arg_iter {
        if arg.as_encoded_bytes().starts_with(b"-") {
            for c in arg.to_string_lossy().chars().skip(1) {
                match c {
                    'a' => all = true,
                    'l' => long = true,
                    _ => {
                        eprintln!("ls: invalid option -- '{}'", c);
                        std::process::exit(2);
                    }
                }
            }
        } else {
            if dir_path.is_some() {
                eprintln!("ls: extra operand '{}'", arg.to_string_lossy());
                std::process::exit(2);
            }
            dir_path = Some(arg);
        }
    }

    let dir = dir_path.unwrap_or_else(|| OsString::from("."));

    let mut names: Vec<OsString> = Vec::new();
    for ent in read_dir(&dir)? {
        let ent = ent?;
        let name = ent.file_name();
        if !all && name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        names.push(name);
    }

    if all {
        names.push(OsString::from("."));
        names.push(OsString::from(".."));
    }

    names.sort();

    let (users, groups) = if long {
        (load_names("/etc/passwd"), load_names("/etc/group"))
    } else {
        (HashMap::new(), HashMap::new())
    };
    for name in &names {
        if long {
            let path = Path::new(&dir).join(name);
            let meta = symlink_metadata(&path)?;
            println!(
                "{} {} {} {} {} {} {}",
                mode_string(&meta),
                meta.nlink(),
                name_or_id(&users, meta.uid()),
                name_or_id(&groups, meta.gid()),
                meta.len(),
                time_string(&meta),
                name.to_string_lossy()
            );
        } else {
            print!("{} ", name.to_string_lossy());
        }
    }

    if !long && !names.is_empty() {
        println!();
    }

    Ok(())
}

fn mode_string(meta: &Metadata) -> String {
    let mut s = String::new();

    let ft = meta.file_type();
    let kind = if ft.is_dir() {
        'd'
    } else if ft.is_symlink() {
        'l'
    } else {
        '-'
    };
    s.push(kind);

    let mode = meta.permissions().mode();
    let bits = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'), // owner
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'), // group
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'), // others
    ];

    for (bit, letter) in bits {
        s.push(if mode & bit != 0 { letter } else { '-' });
    }

    s
}

fn load_names(path: &str) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    for line in content.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 3 {
            continue;
        }
        if let Ok(id) = fields[2].parse::<u32>() {
            map.entry(id).or_insert_with(|| fields[0].to_string());
        }
    }

    map
}

fn name_or_id(map: &HashMap<u32, String>, id: u32) -> String {
    match map.get(&id) {
        Some(name) => name.clone(),
        None => id.to_string(),
    }
}

fn time_string(meta: &Metadata) -> String {
    let Ok(modified) = meta.modified() else {
        return String::from("?");
    };
    let dt: DateTime<Local> = DateTime::from(modified);

    let six_months = Duration::from_secs(31_556_952 / 2);
    let recent = match SystemTime::now().duration_since(modified) {
        Ok(age) => age < six_months,
        Err(_) => false,
    };
    if recent {
        dt.format("%b %e %H:%M").to_string()
    } else {
        dt.format("%b %e  %Y").to_string()
    }
}
