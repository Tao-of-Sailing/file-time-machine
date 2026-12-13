use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::store::{Error, Result};

pub fn png(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

fn utf8(bytes: Option<&[u8]>) -> Result<&str> {
    let bytes = bytes.unwrap_or_default();
    if !bytes.contains(&0) {
        if let Ok(text) = std::str::from_utf8(bytes) {
            return Ok(text);
        }
    }
    Err(Error::Message("暂只支持UTF-8文本差异"))
}

fn lines(text: &str) -> Vec<&str> {
    let mut output = Vec::new();
    let mut chars = text.char_indices().peekable();
    let mut start = 0;
    while let Some((at, ch)) = chars.next() {
        if matches!(ch, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            let end = if ch == '\r' && chars.peek().is_some_and(|(_, next)| *next == '\n') {
                chars.next().unwrap().0 + 1
            } else {
                at + ch.len_utf8()
            };
            output.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        output.push(&text[start..]);
    }
    output
}

type Match = (usize, usize, usize);

// Same longest contiguous block and tie order as SequenceMatcher(autojunk=False).
fn matching_blocks(old: &[&str], new: &[&str], autojunk: bool) -> Vec<Match> {
    if old.is_empty() || new.is_empty() {
        return vec![(old.len(), new.len(), 0)];
    }
    let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, line) in new.iter().enumerate() {
        positions.entry(line).or_default().push(i);
    }
    if autojunk && new.len() >= 200 {
        positions.retain(|_, indices| indices.len() <= new.len() / 100 + 1);
    }
    let mut queue = vec![(0, old.len(), 0, new.len())];
    let mut matches = Vec::new();
    while let Some((a, z, b, y)) = queue.pop() {
        let (mut x, mut w, mut size) = (a, b, 0);
        // One diagonal per possible end position. Stamps distinguish a gap from
        // a match on the preceding line, without clearing a whole table per row.
        // Visit right to left so the predecessor still belongs to the last row.
        if old[a..z] == new[b..y] {
            size = z - a;
        } else {
            let mut diagonal = vec![(0usize, 0usize); y - b + 1];
            for (i, line) in old.iter().enumerate().take(z).skip(a) {
                let Some(indices) = positions.get(line) else { continue };
                let range = indices.partition_point(|j| *j < b)..indices.partition_point(|j| *j < y);
                for &j in indices[range].iter().rev() {
                    let (last, length) = diagonal[j - b];
                    let n = if last == i { length + 1 } else { 1 };
                    diagonal[j - b + 1] = (i + 1, n);
                    // Preserve the earliest start on both sides for equal lengths.
                    if n > size || (n == size && i + 1 - n == x && j + 1 - n < w) {
                        (x, w, size) = (i + 1 - n, j + 1 - n, n);
                    }
                }
            }
        }
        while x > a && w > b && old[x - 1] == new[w - 1] {
            x -= 1;
            w -= 1;
            size += 1;
        }
        while x + size < z && w + size < y && old[x + size] == new[w + size] {
            size += 1;
        }
        if size != 0 {
            matches.push((x, w, size));
            if a < x && b < w {
                queue.push((a, x, b, w));
            }
            if x + size < z && w + size < y {
                queue.push((x + size, z, w + size, y));
            }
        }
    }
    matches.sort_unstable();
    let mut merged: Vec<Match> = Vec::new();
    for (a, b, n) in matches {
        if let Some((x, y, size)) = merged.last_mut() {
            if *x + *size == a && *y + *size == b {
                *size += n;
                continue;
            }
        }
        merged.push((a, b, n));
    }
    merged.push((old.len(), new.len(), 0));
    merged
}

pub fn compare(old: Option<&[u8]>, new: Option<&[u8]>) -> Result<Value> {
    if old.is_some_and(is_png) || new.is_some_and(is_png) {
        return Ok(json!({"images": [
            old.filter(|bytes| is_png(bytes)).map(png), new.filter(|bytes| is_png(bytes)).map(png)],
            "absent": [old.is_none(), new.is_none()]}));
    }
    let old = lines(utf8(old)?);
    let new = lines(utf8(new)?);
    let mut rows = Vec::new();
    let mut blocks = Vec::new();
    let mut start = (0, 0);
    for (a, b, n) in matching_blocks(&old, &new, false) {
        let (old_count, new_count) = (a - start.0, b - start.1);
        if old_count > 0 && new_count > 0 {
            blocks.push(json!({"start": rows.len(), "old_count": old_count, "new_count": new_count}));
        }
        for off in 0..old_count.max(new_count) {
            let li = (off < old_count).then_some(start.0 + off);
            let ri = (off < new_count).then_some(start.1 + off);
            rows.push(row(&old, &new, li, ri, true));
        }
        for off in 0..n {
            rows.push(row(&old, &new, Some(a + off), Some(b + off), false));
        }
        start = (a + n, b + n);
    }
    Ok(json!({"rows": rows, "blocks": blocks}))
}

pub fn unified(old: Option<&[u8]>, new: Option<&[u8]>, path: &str) -> Result<String> {
    use std::fmt::Write;
    let old = lines(utf8(old)?);
    let new = lines(utf8(new)?);
    let mut edits = Vec::new();
    let mut start = (0, 0);
    // Each entry retains the offsets before that line, including zero-length sides.
    for (a, b, n) in matching_blocks(&old, &new, true) {
        edits.extend((start.0..a).map(|i| ('-', i, start.1, old[i])));
        edits.extend((start.1..b).map(|i| ('+', a, i, new[i])));
        edits.extend((0..n).map(|i| (' ', a + i, b + i, old[a + i])));
        start = (a + n, b + n);
    }
    let ranges = edits.iter().enumerate().filter(|(_, edit)| edit.0 != ' ').map(|(i, _)| {
        (i.saturating_sub(3), (i + 4).min(edits.len()))
    });
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (a, b) in ranges {
        if let Some(last) = groups.last_mut().filter(|last| a <= last.1) {
            last.1 = b;
        } else {
            groups.push((a, b));
        }
    }
    if groups.is_empty() { return Ok(String::new()); }
    let range = |start, count| match count {
        0 => format!("{start},0"),
        1 => format!("{}", start + 1),
        _ => format!("{},{count}", start + 1),
    };
    let mut result = format!("--- before/{path}\n+++ after/{path}\n");
    for (a, b) in groups {
        let group = &edits[a..b];
        let old_count = group.iter().filter(|edit| edit.0 != '+').count();
        let new_count = group.iter().filter(|edit| edit.0 != '-').count();
        writeln!(result, "@@ -{} +{} @@", range(group[0].1, old_count), range(group[0].2, new_count)).unwrap();
        for &(mark, _, _, line) in group {
            result.push(mark);
            result.push_str(line);
            if !line.ends_with('\n') {
                result.push_str("\n\\ No newline at end of file\n");
            }
        }
    }
    Ok(result)
}

fn row(old: &[&str], new: &[&str], left: Option<usize>, right: Option<usize>, change: bool) -> Value {
    json!({
        "old_number": left.map(|i| i + 1),
        "new_number": right.map(|i| i + 1),
        "old_text": left.map(|i| old[i]).unwrap_or_default(),
        "new_text": right.map(|i| new[i]).unwrap_or_default(),
        "old_mark": if change && left.is_some() { "−" } else { "" },
        "new_mark": if change && right.is_some() { "+" } else { "" },
    })
}
