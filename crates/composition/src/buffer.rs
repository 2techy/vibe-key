use crate::unicode::{Shape, Tone, render_letter};

pub(crate) const MAX_BUFFER_LEN: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Letter {
    pub(crate) base: char,
    pub(crate) uppercase: bool,
    pub(crate) shape: Shape,
    pub(crate) stroked: bool,
}

impl Letter {
    pub(crate) fn from_ascii(ch: char) -> Option<Self> {
        if !ch.is_ascii_alphabetic() {
            return None;
        }

        Some(Self {
            base: ch.to_ascii_lowercase(),
            uppercase: ch.is_ascii_uppercase(),
            shape: Shape::Plain,
            stroked: false,
        })
    }

    pub(crate) const fn is_vowel(self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Buffer {
    letters: [Letter; MAX_BUFFER_LEN],
    len: usize,
    tone: Tone,
    tone_position: Option<usize>,
}

impl Buffer {
    pub(crate) fn new() -> Self {
        Self {
            letters: [Letter {
                base: 'a',
                uppercase: false,
                shape: Shape::Plain,
                stroked: false,
            }; MAX_BUFFER_LEN],
            len: 0,
            tone: Tone::None,
            tone_position: None,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.tone = Tone::None;
        self.tone_position = None;
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(crate) fn letters(&self) -> &[Letter] {
        &self.letters[..self.len]
    }

    pub(crate) fn push(&mut self, letter: Letter) -> bool {
        if self.len == MAX_BUFFER_LEN {
            return false;
        }
        self.letters[self.len] = letter;
        self.len += 1;
        true
    }

    pub(crate) fn remove(&mut self, index: usize) -> Option<Letter> {
        if index >= self.len {
            return None;
        }

        let removed = self.letters[index];
        self.letters.copy_within(index + 1..self.len, index);
        self.len -= 1;
        match self.tone_position {
            Some(position) if position == index => {
                self.tone = Tone::None;
                self.tone_position = None;
            }
            Some(position) if position > index => self.tone_position = Some(position - 1),
            _ => {}
        }
        if !self.letters().iter().any(|letter| letter.is_vowel()) {
            self.tone = Tone::None;
            self.tone_position = None;
        }
        Some(removed)
    }

    pub(crate) const fn tone(&self) -> Tone {
        self.tone
    }

    pub(crate) fn set_tone(&mut self, tone: Tone, position: Option<usize>) {
        self.tone = tone;
        self.tone_position = (tone != Tone::None).then_some(position).flatten();
    }

    pub(crate) fn relocate_tone(&mut self, position: Option<usize>) {
        if self.tone != Tone::None {
            self.tone_position = position;
        }
    }

    pub(crate) fn set_shape(&mut self, index: usize, shape: Shape) {
        if let Some(letter) = self.letters[..self.len].get_mut(index) {
            letter.shape = shape;
        }
    }

    pub(crate) fn set_stroked(&mut self, index: usize, value: bool) {
        if let Some(letter) = self.letters[..self.len].get_mut(index) {
            letter.stroked = value;
        }
    }

    pub(crate) fn render(&self) -> String {
        let mut text = String::with_capacity(self.len * 3);
        self.render_into(&mut text);
        text
    }

    pub(crate) fn render_into(&self, text: &mut String) {
        text.clear();
        text.reserve(self.len * 3);
        for (index, letter) in self.letters().iter().copied().enumerate() {
            let tone = if self.tone_position == Some(index) {
                self.tone
            } else {
                Tone::None
            };
            text.push(render_letter(letter, tone));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_buffer_never_exceeds_its_fixed_limit_and_removing_a_letter_keeps_tone_position_aligned()
     {
        buffer_never_exceeds_its_fixed_limit();
        removing_a_letter_keeps_tone_position_aligned();
    }

    fn buffer_never_exceeds_its_fixed_limit() {
        let mut buffer = Buffer::new();
        let letter = Letter::from_ascii('a').unwrap();
        for _ in 0..MAX_BUFFER_LEN {
            assert!(buffer.push(letter));
        }
        assert!(!buffer.push(letter));
        assert_eq!(buffer.len(), MAX_BUFFER_LEN);
    }

    fn removing_a_letter_keeps_tone_position_aligned() {
        let mut buffer = Buffer::new();
        for ch in "uwo".chars() {
            buffer.push(Letter::from_ascii(ch).unwrap());
        }
        buffer.set_tone(Tone::Acute, Some(2));

        assert_eq!(buffer.remove(1).map(|letter| letter.base), Some('w'));
        assert_eq!(buffer.render(), "uó");
    }
}
