//! The format specifiers in the texts of a catalogue, such as `%lld` and `%(name)@`.

/// `%2$(name)5.1f`, or a `%#@name@` that stands for one of the substitutions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Specifier {
    pub(super) position: Option<usize>,
    pub(super) name: Option<String>,
    /// The sign, the width and the precision.
    pub(super) flags: String,
    /// The length and the type: `lld`. `#` is a substitution, and `arg` its value.
    pub(super) conversion: String,
    /// Whether it is the value of a substitution, which has the name.
    pub(super) is_substitution: bool,
}

pub(super) const SUBSTITUTION: &str = "#";
pub(super) const VALUE: &str = "arg";

impl Specifier {
    /// As it is in a message, without its position.
    pub(super) fn text(&self) -> String {
        let name = self.name.as_ref().map(|name| format!("({name})"));
        let name = name.unwrap_or_default();
        format!("%{name}{}{}", self.flags, self.conversion)
    }

    /// As it is in the text of a catalogue.
    pub(super) fn source(&self) -> String {
        let text = match &self.name {
            Some(name) if self.conversion == SUBSTITUTION => format!("%#@{name}@"),
            _ => self.text(),
        };
        match self.position {
            Some(position) => format!("%{position}${}", &text[1..]),
            None => text,
        }
    }
}

/// A part of a text.
pub(super) enum Piece<'a> {
    Text(&'a str),
    Specifier(Specifier),
}

/// Split a text at its specifiers. As in Xcode, one that is not complete is just text.
pub(super) fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let (mut start, mut at) = (0, 0);
    while let Some(found) = text[at..].find('%') {
        let percent = at + found;
        let rest = &text[percent + 1..];
        if rest.starts_with('%') {
            at = percent + 2;
            continue;
        }
        let Some((specifier, length)) = specifier(rest) else {
            at = percent + 1;
            continue;
        };
        pieces.push(Piece::Text(&text[start..percent]));
        pieces.push(Piece::Specifier(specifier));
        at = percent + 1 + length;
        start = at;
    }
    pieces.push(Piece::Text(&text[start..]));
    pieces
}

/// Read the specifier after a percent sign, and its length.
pub(super) fn specifier(text: &str) -> Option<(Specifier, usize)> {
    let mut specifier = Specifier::default();
    let mut rest = text;
    if let Some((number, after)) = rest.split_once('$')
        && !number.starts_with('0')
        && number.bytes().all(|it| it.is_ascii_digit())
        && let Ok(position) = number.parse()
    {
        specifier.position = Some(position);
        rest = after;
    }
    if let Some((name, after)) = rest.strip_prefix("#@").and_then(|it| it.split_once('@'))
        && !name.is_empty()
    {
        specifier.name = Some(name.to_string());
        specifier.conversion = SUBSTITUTION.to_string();
        return Some((specifier, text.len() - after.len()));
    }
    if let Some((name, after)) = rest.strip_prefix('(').and_then(|it| it.split_once(')'))
        && !name.is_empty()
    {
        specifier.name = Some(name.to_string());
        rest = after;
    }
    if let Some(after) = rest.strip_prefix(VALUE) {
        specifier.conversion = VALUE.to_string();
        return Some((specifier, text.len() - after.len()));
    }
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let sign = usize::from(rest.starts_with(['+', '-']));
    let mut flags = sign + digits(&rest[sign..]);
    if let Some(precision) = rest[flags..].strip_prefix('.') {
        flags += 1 + Some(digits(precision)).filter(|length| *length > 0)?;
    }
    let (flags, conversion) = rest.split_at(flags);
    let length = conversion_length(conversion)?;
    specifier.flags = flags.to_string();
    specifier.conversion = conversion[..length].to_string();
    Some((specifier, text.len() - conversion.len() + length))
}

/// The length of a type such as `d` or `lld` at the start of the text.
fn conversion_length(text: &str) -> Option<usize> {
    let lengths = ["hh", "h", "ll", "l", "q", "z", "t", "j", "L", ""];
    let length = lengths.into_iter().find(|it| text.starts_with(it))?;
    let kind = text[length.len()..].chars().next()?;
    let is_known = match kind {
        'd' | 'i' | 'o' | 'u' | 'x' | 'D' | 'O' | 'U' | 'X' => length != "L",
        'a' | 'e' | 'f' | 'g' | 'A' | 'E' | 'F' | 'G' => matches!(length, "" | "l" | "L"),
        '@' | 'c' | 'C' | 's' | 'S' | 'p' => length.is_empty(),
        _ => false,
    };
    is_known.then_some(length.len() + 1)
}

/// The text as the system reads it, which knows no names of arguments: `%(name)@` is `%@`.
pub(super) fn without_names(text: &str) -> String {
    let mut out = String::new();
    for piece in pieces(text) {
        match piece {
            Piece::Text(text) => out += text,
            Piece::Specifier(specifier) if specifier.conversion == SUBSTITUTION => {
                out += &specifier.source();
            }
            Piece::Specifier(specifier) => {
                let name = None;
                out += &Specifier { name, ..specifier }.source();
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compared with `xcstringstool compile`.
    #[test]
    fn names_of_arguments_are_left_out() {
        for (text, expected) in [
            ("Hi %(name)@!", "Hi %@!"),
            ("%1$(a)@ %2$(b)05lld", "%1$@ %2$05lld"),
            ("%(a)@ 100%", "%@ 100%"),
            ("%%(a)@", "%%(a)@"),
            ("%arg x", "%arg x"),
            ("50% of %d", "50% of %d"),
        ] {
            assert_eq!(without_names(text), expected);
        }
    }
}
