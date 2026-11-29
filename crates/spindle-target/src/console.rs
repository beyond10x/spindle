//! A guest's serial console without the kernel's messages.
//!
//! The guest kernel writes its records onto the same serial console as the guest's own programs,
//! and a record can land inside a line a program is writing: `spindle-init: exit code=0` and its
//! `\n` are two writes, and a `printk` between them leaves
//! `spindle-init: exit code=0[    6.041287] net eth0: …\n\n`. [`without_kernel_records`] takes
//! the records out, so the program's line reads whole again, and keeps where each kept byte was in
//! the console as it was written.
//!
//! A kernel record is `[`, optional spaces, one or more digits, `.`, exactly six digits, `]` (the
//! kernel's `[%5lu.%06lu]` prefix), and the rest of its line up to and including its line end. The
//! records are removed from the last start to the first, each up to the first line end after its
//! start in the text that is left, so a record cut by another loses the inner one first and then
//! its own tail. A record with no line end after it runs to the end of the console.

/// A run of the cleaned text that was kept from the console as written: it starts at `cleaned` in
/// the cleaned text and at `raw` in the console, and is `len` bytes long in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub cleaned: usize,
    pub raw: usize,
    pub len: usize,
}

/// A console with every kernel record removed, and the runs of it that were kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    text: String,
    segments: Vec<Segment>,
}

impl Cleaned {
    /// The console without kernel records.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The kept runs, in order: one for each run of the console between two removed records.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The offset in the console as written of the byte at `cleaned` in the cleaned text. An
    /// offset at or past the end of the cleaned text maps past the end of the last kept run.
    pub fn raw_offset(&self, cleaned: usize) -> usize {
        let after = self
            .segments
            .partition_point(|segment| segment.cleaned <= cleaned);
        match after.checked_sub(1).map(|index| self.segments[index]) {
            Some(segment) => segment.raw + (cleaned - segment.cleaned),
            None => cleaned,
        }
    }
}

/// `console` with every kernel record removed (see the module).
pub fn without_kernel_records(console: &str) -> Cleaned {
    let bytes = console.as_bytes();
    let starts: Vec<usize> = console
        .match_indices('[')
        .map(|(start, _)| start)
        .filter(|&start| record_prefix(&bytes[start..]))
        .collect();
    let mut removed = vec![false; bytes.len()];
    for &start in starts.iter().rev() {
        for (at, &byte) in bytes.iter().enumerate().skip(start) {
            if removed[at] {
                continue;
            }
            removed[at] = true;
            if byte == b'\n' {
                break;
            }
        }
    }
    let mut text = String::with_capacity(console.len());
    let mut segments = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if removed[at] {
            at += 1;
            continue;
        }
        let end = removed[at..]
            .iter()
            .position(|&gone| gone)
            .map_or(bytes.len(), |len| at + len);
        segments.push(Segment {
            cleaned: text.len(),
            raw: at,
            len: end - at,
        });
        // A removed run starts at a record's `[` and ends after a `\n` or at the end, so both
        // ends of a kept run are character boundaries.
        text.push_str(&console[at..end]);
        at = end;
    }
    Cleaned { text, segments }
}

/// Whether `text` starts with a kernel record's prefix, `[`, spaces, digits, `.`, six digits, `]`.
fn record_prefix(text: &[u8]) -> bool {
    let Some(rest) = text.strip_prefix(b"[") else {
        return false;
    };
    let rest = &rest[rest.iter().take_while(|&&byte| byte == b' ').count()..];
    let seconds = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if seconds == 0 {
        return false;
    }
    let Some(rest) = rest[seconds..].strip_prefix(b".") else {
        return false;
    };
    let fraction = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    fraction == 6 && rest.get(6) == Some(&b']')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cleaned_offsets_point_into_the_raw_console() {
        let raw = "boot\nspindle-init: exi[    6.041287] net eth[    6.053985] x\n5\nt code=0\nend";
        let cleaned = without_kernel_records(raw);
        assert_eq!(cleaned.text(), "boot\nspindle-init: exit code=0\nend");
        assert!(
            cleaned.segments().len() > 1,
            "the records split the console into several kept runs: {:?}",
            cleaned.segments()
        );
        let mut next = 0;
        for segment in cleaned.segments() {
            assert_eq!(segment.cleaned, next, "the kept runs tile the cleaned text");
            assert_eq!(
                &raw[segment.raw..segment.raw + segment.len],
                &cleaned.text()[segment.cleaned..segment.cleaned + segment.len],
                "{segment:?} addresses the same bytes in the raw console"
            );
            next += segment.len;
        }
        assert_eq!(next, cleaned.text().len());

        let report = cleaned
            .text()
            .find("spindle-init: exi")
            .expect("the report is in the cleaned text");
        let raw_report = raw.find("spindle-init: exi").expect("and in the raw one");
        assert_eq!(cleaned.raw_offset(report), raw_report);
        let value = cleaned.text().find("code=0").expect("the value is kept") + "code=".len();
        assert_eq!(&raw[cleaned.raw_offset(value)..][..1], "0");
        let tail = cleaned.text().find("end").expect("the last line is kept");
        assert_eq!(&raw[cleaned.raw_offset(tail)..], "end");
    }

    #[test]
    fn only_a_full_record_prefix_is_a_record() {
        for text in [
            "[1.5]\n",
            "[ 1.12345]\n",
            "[ 1.1234567]\n",
            "[ .123456]\n",
            "[a1.123456]\n",
            "[ 1.123456 ]\n",
            "[not a record]\n",
        ] {
            assert_eq!(
                without_kernel_records(text).text(),
                text,
                "{text:?} is kept"
            );
        }
        assert_eq!(without_kernel_records("[1.123456]x\r\ny").text(), "y");
        assert_eq!(without_kernel_records("a[    1.123456] no end").text(), "a");
    }
}
