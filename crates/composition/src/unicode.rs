use crate::buffer::Letter;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shape {
    #[default]
    Plain,
    Circumflex,
    Breve,
    Horn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tone {
    #[default]
    None,
    Acute,
    Grave,
    Hook,
    Tilde,
    Dot,
}

impl Tone {
    const fn index(self) -> usize {
        match self {
            Self::None => 0,
            Self::Acute => 1,
            Self::Grave => 2,
            Self::Hook => 3,
            Self::Tilde => 4,
            Self::Dot => 5,
        }
    }
}

pub(crate) fn render_letter(letter: Letter, tone: Tone) -> char {
    let rendered = if letter.base == 'd' && letter.stroked {
        'đ'
    } else if letter.is_vowel() {
        vowel_row(letter.base, letter.shape)
            .map(|row| row[tone.index()])
            .unwrap_or(letter.base)
    } else {
        letter.base
    };

    if letter.uppercase {
        rendered.to_uppercase().next().unwrap_or(rendered)
    } else {
        rendered
    }
}

pub(crate) fn vowel_without_tone(letter: Letter) -> char {
    render_letter(letter, Tone::None)
        .to_lowercase()
        .next()
        .unwrap_or(letter.base)
}

fn vowel_row(base: char, shape: Shape) -> Option<&'static [char; 6]> {
    Some(match (base, shape) {
        ('a', Shape::Plain) => &['a', 'á', 'à', 'ả', 'ã', 'ạ'],
        ('a', Shape::Breve) => &['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
        ('a', Shape::Circumflex) => &['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
        ('e', Shape::Plain) => &['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
        ('e', Shape::Circumflex) => &['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
        ('i', Shape::Plain) => &['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
        ('o', Shape::Plain) => &['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
        ('o', Shape::Circumflex) => &['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
        ('o', Shape::Horn) => &['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
        ('u', Shape::Plain) => &['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
        ('u', Shape::Horn) => &['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
        ('y', Shape::Plain) => &['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(base: char, shape: Shape, uppercase: bool) -> Letter {
        Letter {
            base,
            uppercase,
            shape,
            stroked: false,
        }
    }

    #[test]
    fn renders_all_vietnamese_vowel_families() {
        assert_eq!(
            render_letter(letter('a', Shape::Breve, false), Tone::Tilde),
            'ẵ'
        );
        assert_eq!(
            render_letter(letter('e', Shape::Circumflex, false), Tone::Dot),
            'ệ'
        );
        assert_eq!(
            render_letter(letter('o', Shape::Horn, true), Tone::Grave),
            'Ờ'
        );
        assert_eq!(
            render_letter(letter('u', Shape::Horn, false), Tone::Hook),
            'ử'
        );
    }
}
