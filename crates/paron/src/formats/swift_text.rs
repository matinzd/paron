//! Text in the code that paron writes, with the escapes that Apple's tools use.

/// Escape the text of a string in Swift. Characters that nobody sees become numbers.
pub(crate) fn escape_swift(text: &str) -> String {
    escape(text, |character| {
        format!("\\u{{{:X}}}", u32::from(character))
    })
}

/// Escape the text of a string in C, in the same way.
pub(crate) fn escape_c(text: &str) -> String {
    escape(text, |character| {
        let mut bytes = [0; 4];
        let bytes = character.encode_utf8(&mut bytes).bytes();
        bytes.map(|byte| format!("\\x{byte:02X}")).collect()
    })
}

fn escape(text: &str, number: fn(char) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' | '"' | '\'' => out.extend(['\\', character]),
            '\0' => out.push_str("\\0"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if character.is_control() || is_format(character) => {
                out.push_str(&number(character));
            }
            _ => out.push(character),
        }
    }
    out
}

/// The category `Cf` of Unicode.
fn is_format(character: char) -> bool {
    matches!(
        character,
        '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}'
            | '\u{890}'..='\u{891}' | '\u{8E2}' | '\u{180E}' | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{110BD}' | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}' | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}' | '\u{E0001}' | '\u{E0020}'..='\u{E007F}'
    )
}
