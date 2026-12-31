use std::{ops::Range, sync::Arc};

pub struct Verse {
    pub book: usize,
    pub chapter: u16,
    pub number: u16,
    pub text: Arc<str>,
    normalized: String,
}
pub struct Book {
    pub name: &'static str,
    pub aliases: Vec<String>,
}
pub struct Bible {
    pub verses: Vec<Verse>,
    pub books: Vec<Book>,
}

pub fn normalize(s: &str) -> String {
    folded(s, |_, _| {})
}
/// `kept` receives each byte of the result and the byte of the original it comes from.
fn folded(s: &str, mut kept: impl FnMut(usize, usize)) -> String {
    let mut result = String::with_capacity(s.len());
    let chars = s
        .char_indices()
        .flat_map(|(at, c)| c.to_lowercase().map(move |c| (at, c)));
    for (at, ch) in chars {
        let mapped = match ch {
            'á' | 'à' => 'a',
            'é' | 'è' => 'e',
            'í' | 'ì' => 'i',
            'ó' | 'ò' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ã' | 'â' => 'a',
            'õ' | 'ô' => 'o',
            'ê' => 'e',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ if !result.ends_with(' ') && !result.is_empty() => ' ',
            _ => continue,
        };
        for byte in result.len()..result.len() + mapped.len_utf8() {
            kept(byte, at);
        }
        result.push(mapped);
    }
    if result.ends_with(' ') {
        result.pop();
    }
    result
}
/// Paragraph marks, and the brackets around words that the original language omits.
fn plain(text: &str) -> String {
    text.replace(['[', ']', '¶'], " ")
        .replace("***", "")
        .split_whitespace()
        .fold(String::with_capacity(text.len()), |mut out, word| {
            if !out.is_empty() && !word.starts_with([',', '.', ';', ':', ')', '?', '!']) {
                out.push(' ');
            }
            out + word
        })
}
/// Parts of the original text that answer a search: the whole phrase, or else
/// each of its words. Where a word stands alone, others that contain it are left.
pub fn marks(text: &str, query: &str) -> Vec<Range<usize>> {
    let query = normalize(query);
    if query.is_empty() {
        return vec![];
    }
    let mut origin = Vec::with_capacity(text.len());
    let plain = folded(text, |_, at| origin.push(at));
    let words: Vec<&str> = query.split(' ').collect();
    let find = |needle: &str| {
        let best = closeness(&plain, needle, &[needle]);
        plain
            .match_indices(needle)
            .map(|(at, _)| at..at + needle.len())
            .filter(|r| {
                let starts = r.start == 0 || plain.as_bytes()[r.start - 1] == b' ';
                let ends = r.end == plain.len() || plain.as_bytes()[r.end] == b' ';
                match best {
                    0 => starts && ends,
                    1 => starts,
                    _ => true,
                }
            })
            .collect::<Vec<_>>()
    };
    let mut found = if closeness(&plain, &query, &[&query]) < 2 {
        find(&query)
    } else {
        words.iter().flat_map(|w| find(w)).collect()
    };
    found.sort_unstable_by_key(|r| (r.start, r.end));
    let mut parts: Vec<Range<usize>> = Vec::with_capacity(found.len());
    for r in found {
        let last = origin[r.end - 1];
        let end = last + text[last..].chars().next().map_or(0, char::len_utf8);
        let start = origin[r.start];
        match parts.last_mut() {
            Some(before) if start < before.end => before.end = before.end.max(end),
            _ => parts.push(start..end),
        }
    }
    parts
}
/// How a verse has the words: as whole ones, as beginnings or inside others.
/// «amor» goes before «amorreo», and «amorreo» before «clamor».
fn closeness(text: &str, phrase: &str, words: &[&str]) -> u8 {
    let place = |needle: &str| {
        let mut best = 2;
        for (at, _) in text.match_indices(needle) {
            if at > 0 && text.as_bytes()[at - 1] != b' ' {
                continue;
            }
            let end = at + needle.len();
            if end == text.len() || text.as_bytes()[end] == b' ' {
                return 0;
            }
            best = 1;
        }
        best
    };
    let together = place(phrase);
    if words.len() == 1 || together < 2 {
        return together;
    }
    2 + words.iter().map(|w| place(w)).max().unwrap_or(2)
}
impl Bible {
    pub fn names() -> Vec<Book> {
        include_str!("../assets/books.tsv")
            .lines()
            .map(|line| {
                let (name, other) = line.split_once('\t').unwrap();
                Book {
                    name,
                    aliases: std::iter::once(normalize(name).replace(' ', ""))
                        .chain(other.split_whitespace().map(String::from))
                        .collect(),
                }
            })
            .collect()
    }
    /// Reina-Valera 1909. Its list of references is the one that marks and services keep.
    pub fn load() -> Self {
        let books = Self::names();
        let mut verses = Vec::with_capacity(31102);
        let mut prev = "";
        let mut book = 0;
        for line in include_str!("../assets/rv1909.txt").lines() {
            let (code, body) = line.split_once(' ').unwrap();
            if code != prev {
                if !prev.is_empty() {
                    book += 1
                }
                prev = code;
            }
            let (reference, text) = body.split_once(' ').unwrap_or((body, ""));
            let (chapter, number) = reference.split_once(':').unwrap();
            verses.push(Verse {
                book,
                chapter: chapter.parse().unwrap(),
                number: number.parse().unwrap(),
                text: text.trim().into(),
                normalized: normalize(text),
            });
        }
        assert_eq!(books.len(), book + 1);
        Self { books, verses }
    }
    /// Another version on the same references, so changing it never moves a mark.
    pub fn with(text: &str, exact: bool) -> Self {
        let mut bible = Self::load();
        let mut found = vec![String::new(); bible.verses.len()];
        let mut code = ("", None);
        let mut last = None;
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((name, body)) = line.split_once(' ') else {
                continue;
            };
            if code.0 != name {
                code = (name, crate::versions::book(name));
            }
            let (reference, words) = body.split_once(' ').unwrap_or((body, ""));
            let Some((book, (c, n))) = code.1.zip(reference.split_once(':')) else {
                continue;
            };
            let (Ok(mut c), Ok(mut n)) = (c.parse::<u16>(), n.parse::<u16>()) else {
                continue;
            };
            let words = if exact {
                words.trim().to_owned()
            } else {
                plain(words)
            };
            if words.is_empty() {
                continue;
            }
            // Some editions print the last words of Romans two chapters earlier.
            if book == 44 && c == 14 && (24..=26).contains(&n) {
                (c, n) = (16, n + 1);
            }
            // A verse that the base does not number stays with the one before it.
            let Some(i) = bible.lookup(book, c, n).or_else(|| {
                last.filter(|i: &usize| {
                    let v = &bible.verses[*i];
                    (v.book, v.chapter) == (book, c)
                })
            }) else {
                continue;
            };
            if !found[i].is_empty() {
                found[i].push(' ');
            }
            found[i].push_str(&words);
            last = Some(i);
        }
        for (v, text) in bible.verses.iter_mut().zip(found) {
            v.normalized = normalize(&text);
            v.text = text.into();
        }
        bible
    }
    pub fn reference(&self, index: usize) -> String {
        let v = &self.verses[index];
        format!("{} {}:{}", self.books[v.book].name, v.chapter, v.number)
    }
    pub fn chapter(&self, index: usize) -> Range<usize> {
        let v = &self.verses[index];
        let key = (v.book, v.chapter);
        self.verses.partition_point(|n| (n.book, n.chapter) < key)
            ..self.verses.partition_point(|n| (n.book, n.chapter) <= key)
    }
    pub fn lookup(&self, book: usize, chapter: u16, number: u16) -> Option<usize> {
        self.verses
            .binary_search_by_key(&(book, chapter, number), |v| (v.book, v.chapter, v.number))
            .ok()
    }
    /// A same-chapter range keeps the rest of the chapter available for live reading.
    pub fn passage(&self, query: &str) -> Option<Range<usize>> {
        let (start, end) = query.split_once(['-', '–', '—'])?;
        let number = end.trim().parse::<u16>().ok()?;
        let normalized = normalize(start);
        let mut pieces = normalized.rsplit(' ');
        pieces.next()?.parse::<u16>().ok()?;
        let chapter = pieces.next()?;
        if !chapter.ends_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let matches = self.search(start);
        let [first] = matches.as_slice() else {
            return None;
        };
        let first = *first;
        let verse = &self.verses[first];
        let last = self.lookup(verse.book, verse.chapter, number)?;
        (last >= first).then_some(first..last + 1)
    }
    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = normalize(query);
        if q.is_empty() {
            return vec![];
        }
        let compact = q.replace(' ', "");
        let end = compact
            .char_indices()
            .find(|(i, c)| {
                *i > 0 && c.is_ascii_digit() && compact[..*i].chars().any(char::is_alphabetic)
            })
            .map_or(compact.len(), |(i, _)| i);
        let prefix = &compact[..end];
        let exact = |name: &str| {
            self.books
                .iter()
                .any(|b| b.aliases.iter().any(|s| s == name))
        };
        // «San Mateo» is Mateo, but «santi» is Santiago.
        let prefix = match prefix.strip_prefix("san") {
            Some(name)
                if name.len() > 1
                    && !self.books.iter().any(|b| b.aliases[0].starts_with(prefix)) =>
            {
                name
            }
            _ => prefix,
        };
        // With a chapter, any beginning of the name will do: «mate 5:23».
        let partial = !exact(prefix) && end < compact.len() && prefix.len() > 1;
        let mut matches = vec![];
        for (book, b) in self.books.iter().enumerate() {
            if b.aliases.iter().any(|s| s == prefix)
                || (partial && b.aliases[0].starts_with(prefix))
            {
                let before = matches.len();
                let digits = &compact[end..];
                if digits.is_empty() {
                    matches.extend(self.lookup(book, 1, 1));
                    continue;
                }
                if !digits.chars().all(|c| c.is_ascii_digit()) || digits.len() > 6 {
                    continue;
                }
                let nums: Vec<_> = q
                    .split(' ')
                    .rev()
                    .take_while(|n| n.chars().all(|c| c.is_ascii_digit()))
                    .collect();
                if nums.len() == 2 {
                    if let (Ok(ch), Ok(v)) = (nums[1].parse(), nums[0].parse()) {
                        matches.extend(self.lookup(book, ch, v))
                    }
                } else if nums.len() == 1 && nums[0] != digits && q.contains(' ') {
                    let at = digits.len() - nums[0].len();
                    if let (Ok(ch), Ok(v)) = (digits[..at].parse(), nums[0].parse()) {
                        matches.extend(self.lookup(book, ch, v))
                    }
                } else if nums.len() <= 1 {
                    if let Ok(ch) = digits.parse() {
                        matches.extend(self.lookup(book, ch, 1))
                    }
                    if !q.ends_with(&format!(" {digits}")) || matches.len() == before {
                        for split in 1..digits.len() {
                            if let (Ok(ch), Ok(v)) =
                                (digits[..split].parse(), digits[split..].parse())
                            {
                                matches.extend(self.lookup(book, ch, v))
                            }
                        }
                    }
                }
                // Other books can begin the same way.
                if !partial {
                    return matches;
                }
            }
        }
        if !matches.is_empty() {
            return matches;
        }
        if !q.contains(' ') && !q.chars().any(|c| c.is_ascii_digit()) {
            matches.extend(
                self.books
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.aliases[0].starts_with(&q))
                    .filter_map(|(b, _)| self.lookup(b, 1, 1)),
            );
            if !matches.is_empty() {
                return matches;
            }
        }
        if q.len() < 3 {
            return vec![];
        }
        self.words(&q)
    }
    /// Every verse with all the words, the closest ones first and each group in
    /// the order of the Bible. Reads the whole text in about a millisecond.
    fn words(&self, q: &str) -> Vec<usize> {
        let words: Vec<&str> = q.split(' ').collect();
        let mut found: Vec<(u8, usize)> = self
            .verses
            .iter()
            .enumerate()
            .filter(|(_, v)| words.iter().all(|w| v.normalized.contains(w)))
            .map(|(i, v)| (closeness(&v.normalized, q, &words), i))
            .collect();
        found.sort_unstable();
        found.into_iter().map(|(_, i)| i).collect()
    }
    pub fn step(&self, idx: usize, forward: bool) -> Option<usize> {
        if forward {
            (idx + 1..self.verses.len()).find(|i| !self.verses[*i].text.is_empty())
        } else {
            (0..idx).rev().find(|i| !self.verses[*i].text.is_empty())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation() {
        let b = Bible::load();
        assert_eq!(b.books.len(), 66);
        assert_eq!(b.verses.len(), 31102);
        assert_eq!(b.verses.iter().filter(|v| v.text.is_empty()).count(), 18);
        assert!(b.verses.windows(2).all(|pair| {
            let [a, b] = pair else { unreachable!() };
            (a.book, a.chapter, a.number) < (b.book, b.chapter, b.number)
        }));
        for (q, name) in [
            ("Jn 4 1", "Juan 4:1"),
            ("juan316", "Juan 3:16"),
            ("1 Co 13:4", "1 Corintios 13:4"),
            ("1jn 1 2", "1 Juan 1:2"),
            ("SAL 23", "Salmos 23:1"),
            ("Génesis 1:1", "Génesis 1:1"),
            ("apoc 21 4", "Apocalipsis 21:4"),
            ("mate 5:23", "Mateo 5:23"),
            ("mate523", "Mateo 5:23"),
            ("San Mateo 5:23", "Mateo 5:23"),
            ("san juan 3 16", "Juan 3:16"),
            ("1 corint 13:4", "1 Corintios 13:4"),
            ("salmo 23", "Salmos 23:1"),
            ("santi 1:5", "Santiago 1:5"),
            ("filip 4:13", "Filipenses 4:13"),
        ] {
            assert_eq!(b.reference(b.search(q)[0]), name)
        }
        assert!(b.search("juan 4:999").is_empty());
        assert!(
            b.search("jehova es mi pastor")
                .contains(&b.search("Salmos 23:1")[0])
        );
        let passage = b.passage("1 Co 13:4–7").unwrap();
        assert_eq!(passage.len(), 4);
        assert_eq!(b.reference(passage.end - 1), "1 Corintios 13:7");
        assert!(b.passage("Jn 4 7-1").is_none());
        assert!(b.passage("Jn 4:2-999").is_none());
        assert!(b.passage("Jn 4-7").is_none());
        let john = b.search("Juan 4:1")[0];
        assert_eq!(b.chapter(john).len(), 54);
        assert_eq!(b.reference(b.step(john, false).unwrap()), "Juan 3:36");
        assert_eq!(b.reference(b.step(john + 53, true).unwrap()), "Juan 5:1");
    }
}

/// A conservative line budget for the default presentation template.
/// Split only on word boundaries, preferring punctuation near the midpoint.
pub fn pages(text: &str) -> Vec<&str> {
    const LIMIT: usize = 195;
    fn divide<'a>(s: &'a str, parts: &mut Vec<&'a str>) {
        let len = s.chars().count();
        if len <= LIMIT {
            parts.push(s);
            return;
        }
        let split = s
            .char_indices()
            .enumerate()
            .filter(|(_, (_, c))| c.is_whitespace())
            .min_by_key(|(i, (offset, _))| {
                let penalty = if s[..*offset].ends_with(['.', ',', ';', ':', '?', '!']) {
                    0
                } else {
                    len / 6
                };
                i.abs_diff(len / 2) + penalty
            });
        if let Some((_, (offset, _))) = split {
            divide(s[..offset].trim_end(), parts);
            divide(s[offset..].trim_start(), parts);
        } else {
            parts.push(s)
        }
    }
    let mut parts = vec![];
    divide(text.trim(), &mut parts);
    parts
}

#[test]
fn every_verse_survives_pagination() {
    let b = Bible::load();
    for v in b.verses.iter().filter(|v| !v.text.is_empty()) {
        let chunks = pages(&v.text);
        assert!(
            chunks
                .iter()
                .all(|c| !c.is_empty() && c.chars().count() <= 195)
        );
        assert!(
            chunks
                .iter()
                .flat_map(|c| c.split_whitespace())
                .eq(v.text.split_whitespace())
        );
    }
    assert_eq!(pages(&b.verses[b.search("jn 4 1")[0]].text).len(), 1);
    assert!(pages(&b.verses[b.search("Est 8:9")[0]].text).len() > 1);
}
#[cfg(test)]
mod names {
    use super::*;
    /// Every beginning of a name long enough to belong to one book finds that book.
    #[test]
    fn any_beginning_of_a_name() {
        let b = Bible::load();
        for (i, book) in b.books.iter().enumerate() {
            let name = &book.aliases[0];
            for (end, _) in name.char_indices().skip(2) {
                let part = &name[..end];
                let found = b.search(&format!("{part} 1:1"));
                let mine = b.lookup(i, 1, 1).unwrap();
                let taken = b.books.iter().any(|b| b.aliases.iter().any(|s| s == part));
                assert!(taken || found.contains(&mine), "{part}");
            }
        }
        // Two books may share it, and then the operator chooses.
        assert!(b.search("ma 5:3").len() > 1);
        assert!(b.search("xyz 5:3").is_empty());
    }
    #[test]
    fn whole_words_come_first_and_nothing_is_left_out() {
        let b = Bible::load();
        let found = b.search("amor");
        let whole = |i: &usize| b.verses[*i].normalized.split(' ').any(|w| w == "amor");
        let total = b.verses.iter().filter(|v| v.normalized.contains("amor"));
        assert_eq!(found.len(), total.count());
        let first = found.iter().take_while(|i| whole(i)).count();
        assert!(first > 60);
        assert!(!found[first..].iter().any(whole));
        assert!(found[..first].is_sorted());
    }
    #[test]
    fn the_words_can_be_apart_and_in_any_order() {
        let b = Bible::load();
        let john = b.search("Juan 3:16")[0];
        assert!(b.search("mundo dios amó").contains(&john));
        assert_eq!(b.search("en el principio crió")[0], 0);
        assert!(b.search("zzz dios").is_empty());
    }
    #[test]
    fn marks_point_at_the_original_text() {
        let shown = |text: &str, q: &str| -> Vec<String> {
            marks(text, q)
                .into_iter()
                .map(|r| text[r].to_owned())
                .collect()
        };
        let john = "«Porque de tal manera AMÓ Dios al mundo, que ha dado…»";
        assert_eq!(shown(john, "mundo dios amo"), ["AMÓ", "Dios", "mundo"]);
        assert_eq!(shown(john, "dios al mundo"), ["Dios al mundo"]);
        assert_eq!(shown(john, "mundo que"), ["mundo, que"]);
        assert_eq!(shown("El amor de los amorreos", "amor"), ["amor"]);
        assert_eq!(shown("De los amorreos", "amor"), ["amor"]);
        assert_eq!(shown("El clamor", "amor"), ["amor"]);
        assert_eq!(shown("Señor, ¡óyeme!", "padre oyeme"), ["óyeme"]);
        assert_eq!(shown("Señor, ¡óyeme!", "señor oyeme"), ["Señor, ¡óyeme"]);
        assert!(shown(john, "  ").is_empty() && shown("", "amor").is_empty());
        // Any verse and any search give valid cuts.
        let b = Bible::load();
        for v in &b.verses {
            for r in marks(&v.text, "de la señor") {
                assert!(!v.text[r].is_empty());
            }
        }
    }
}
