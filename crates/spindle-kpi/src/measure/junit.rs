//! The slowest test of a cargo-nextest JUnit report (`target/nextest/<profile>/junit.xml`): each
//! `<testcase>` start tag's `name`, `classname` and `time` (seconds, a decimal), read without an XML
//! dependency. Text, comments and CDATA sections are skipped, so an escaped `&lt;testcase` in a
//! test's output is no test case.

use anyhow::{Result, anyhow, bail};

/// One test case of a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub name: String,
    pub classname: String,
    /// The `time` attribute as the report writes it.
    pub time: String,
    /// `time` in milliseconds, rounded half up.
    pub ms: i64,
}

/// The slowest test of a report and the number of test cases it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slowest {
    pub case: Case,
    pub cases: usize,
}

/// Reads every test case of a report and answers the slowest, the first of equal times. Refuses a
/// report that names no test case, a case without a `time` of decimal seconds, and a report that
/// is not whole: one with no `<testsuites>` start tag holding a `tests` count, one not closed by
/// `</testsuites>`, and one whose cases read differ in number from its `tests` count.
pub fn slowest(text: &str, what: &str) -> Result<Slowest> {
    let report = tags(text, what)?;
    let mut slowest: Option<Case> = None;
    let mut cases = 0;
    for tag in &report.cases {
        let attribute = |key: &str| attribute(tag, key, what);
        let name = attribute("name")?.unwrap_or_default();
        let classname = attribute("classname")?.unwrap_or_default();
        let time = attribute("time")?
            .ok_or_else(|| anyhow!("{what}: the test case {classname} {name} has no time"))?;
        let ms = millis(&time).ok_or_else(|| {
            anyhow!(
                "{what}: the test case {classname} {name} has the time {time:?}, no decimal seconds"
            )
        })?;
        cases += 1;
        if slowest.as_ref().is_none_or(|s| ms > s.ms) {
            slowest = Some(Case {
                name,
                classname,
                time,
                ms,
            });
        }
    }
    let case = slowest.ok_or_else(|| anyhow!("{what} names no test"))?;
    let header = report
        .header
        .ok_or_else(|| anyhow!("{what} has no <testsuites> start tag: no nextest JUnit report"))?;
    let tests = attribute(header, "tests", what)?
        .ok_or_else(|| anyhow!("{what}: <testsuites> has no tests count"))?;
    let tests: usize = tests
        .parse()
        .map_err(|_| anyhow!("{what}: <testsuites> has the tests count {tests:?}, no integer"))?;
    if !report.closed {
        bail!("{what} does not close with </testsuites> after its last test case: cut short");
    }
    if tests != cases {
        bail!("{what}: <testsuites> counts {tests} tests and {cases} test cases are read");
    }
    Ok(Slowest { case, cases })
}

/// The start tags of a report: the first `<testsuites ...>`, each `<testcase ...>` as its
/// attribute text, and whether a `</testsuites>` follows the last test case.
struct Tags<'a> {
    header: Option<&'a str>,
    cases: Vec<&'a str>,
    closed: bool,
}

fn tags<'a>(text: &'a str, what: &str) -> Result<Tags<'a>> {
    let mut tags = Tags {
        header: None,
        cases: Vec::new(),
        closed: false,
    };
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let skip_to = |end: &str, rest: &'a str| -> Result<&'a str> {
            rest.find(end)
                .map(|n| &rest[n + end.len()..])
                .ok_or_else(|| anyhow!("{what}: a markup section that does not close with {end}"))
        };
        if rest.starts_with("<!--") {
            rest = skip_to("-->", rest)?;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            rest = skip_to("]]>", rest)?;
            continue;
        }
        let close = tag_end(rest).ok_or_else(|| anyhow!("{what}: a tag that does not close"))?;
        let tag = &rest[1..close];
        let named = |name: &str| {
            tag.strip_prefix(name).filter(|after| {
                after
                    .chars()
                    .next()
                    .is_none_or(|c| c.is_whitespace() || c == '/')
            })
        };
        if let Some(attributes) = named("testcase") {
            tags.cases.push(attributes.trim_end_matches('/'));
            tags.closed = false;
        } else if let Some(attributes) = named("testsuites") {
            if tags.header.is_none() {
                tags.header = Some(attributes.trim_end_matches('/'));
            }
        } else if named("/testsuites").is_some() {
            tags.closed = true;
        }
        rest = &rest[close + 1..];
    }
    Ok(tags)
}

/// The index of the `>` that ends the tag `rest` starts with, quotes honoured.
fn tag_end(rest: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in rest.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// The decoded value of the attribute `key` in a start tag's attribute text.
fn attribute(attributes: &str, key: &str, what: &str) -> Result<Option<String>> {
    let mut rest = attributes;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return Ok(None);
        }
        let eq = rest.find('=').ok_or_else(|| {
            anyhow!("{what}: an attribute without a value in the start tag {attributes:?}")
        })?;
        let name = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let quote = after
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'')
            .ok_or_else(|| anyhow!("{what}: the attribute {name} is not quoted"))?;
        let body = &after[1..];
        let end = body
            .find(quote)
            .ok_or_else(|| anyhow!("{what}: the attribute {name} does not close"))?;
        if name == key {
            return decode(&body[..end])
                .map(Some)
                .ok_or_else(|| anyhow!("{what}: the attribute {name} holds an unknown entity"));
        }
        rest = &body[end + 1..];
    }
}

/// XML's five named entities and character references decoded.
fn decode(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(';')? + at;
        let entity = &rest[at + 1..end];
        let c = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16).ok()?
                } else {
                    entity.strip_prefix('#')?.parse().ok()?
                };
                char::from_u32(code)?
            }
        };
        out.push(c);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// Decimal seconds `S` or `S.F` in milliseconds, rounded half up; `None` for any other text.
fn millis(time: &str) -> Option<i64> {
    let (whole, fraction) = time.split_once('.').unwrap_or((time, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty()
        || !digits(whole)
        || !digits(fraction)
        || (time.contains('.') && fraction.is_empty())
    {
        return None;
    }
    let seconds: i64 = whole.parse().ok()?;
    let mut ms = seconds.checked_mul(1000)?;
    let padded = format!("{fraction:0<4}");
    let (thousandths, next) = padded.split_at(3);
    ms = ms.checked_add(thousandths.parse::<i64>().ok()?)?;
    if next.as_bytes()[0] >= b'5' {
        ms = ms.checked_add(1)?;
    }
    Some(ms)
}
