use std::time::{SystemTime, UNIX_EPOCH};

const SIZE_UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} {}", SIZE_UNITS[unit])
    } else {
        format!("{value:.1} {}", SIZE_UNITS[unit])
    }
}

pub fn format_gigabytes(bytes: Option<u64>) -> String {
    match bytes {
        Some(bytes) => format!("{:.1} GB", bytes as f64 / 1024.0_f64.powi(3)),
        None => "unknown".to_string(),
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn relative_time(unix_seconds: u64) -> String {
    let seconds = unix_now().saturating_sub(unix_seconds);
    if seconds < 45 {
        return "just now".to_string();
    }
    if seconds < 90 {
        return "a minute ago".to_string();
    }
    let minutes = (seconds as f64 / 60.0).round() as u64;
    if minutes < 60 {
        return format!("{minutes} minutes ago");
    }
    let hours = (minutes as f64 / 60.0).round() as u64;
    if hours < 36 {
        return if hours == 1 {
            "an hour ago".to_string()
        } else {
            format!("{hours} hours ago")
        };
    }
    let days = (hours as f64 / 24.0).round() as u64;
    if days < 45 {
        return if days == 1 {
            "1 day ago".to_string()
        } else {
            format!("{days} days ago")
        };
    }
    let months = (days as f64 / 30.0).round() as u64;
    if months < 18 {
        return if months == 1 {
            "1 month ago".to_string()
        } else {
            format!("{months} months ago")
        };
    }
    let years = (months as f64 / 12.0).round() as u64;
    if years == 1 {
        "1 year ago".to_string()
    } else {
        format!("{years} years ago")
    }
}

pub fn middle_truncate(value: &str, max: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max {
        return value.to_string();
    }
    let keep = max.saturating_sub(3);
    let head = (keep as f64 * 0.52).ceil() as usize;
    let tail = keep.saturating_sub(head);
    let front: String = chars.iter().take(head).collect();
    let back: String = chars.iter().skip(chars.len() - tail).collect();
    format!("{front}...{back}")
}

pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return "?".to_string();
    }
    if words.len() == 1 {
        let word = words[0];
        let mut chars = word.chars();
        let first = chars.next().unwrap_or('?');
        let second = chars.next().unwrap_or(' ');
        let mut out = String::new();
        out.push(first.to_ascii_uppercase());
        if second != ' ' {
            out.push(second.to_ascii_uppercase());
        }
        return out;
    }
    let first = words[0].chars().next().unwrap_or('?');
    let second = words[1].chars().next().unwrap_or('?');
    format!("{first}{second}").to_uppercase()
}

pub fn library_label(game: &crate::model::GameEntry) -> String {
    if game.source == "manual" {
        return "manual".to_string();
    }
    let Some(path) = &game.library_path else {
        return "manual".to_string();
    };
    path.split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .last()
        .unwrap_or(path)
        .to_string()
}
