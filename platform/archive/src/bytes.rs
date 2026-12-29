//! Reads numbers and texts one after the other, as the engine writes them.

/// What is wrong with a file that has less in it than it says.
const SHORT: &str = "it ends too early";

/// What is wrong with a file if one of its texts cannot be read.
const ILLEGIBLE: &str = "a text in it is damaged";

/// The bytes of a file that are not read yet.
#[derive(Debug, Clone, Copy)]
pub struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    /// Begins with the first of some bytes.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// Begins at a place in some bytes.
    pub fn at(bytes: &'a [u8], place: usize) -> Result<Self, String> {
        bytes.get(place..).map(Self).ok_or_else(|| SHORT.to_owned())
    }

    /// Returns how many bytes are left.
    pub fn left(&self) -> usize {
        self.0.len()
    }

    /// Returns the next bytes.
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(SHORT)?;
        self.0 = rest;
        Ok(taken)
    }

    /// Returns the next bytes, of which there is a fixed number.
    fn next<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], String> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(SHORT)?;
        self.0 = rest;
        Ok(*taken)
    }

    /// Returns a number of one byte.
    pub fn byte(&mut self) -> Result<u8, String> {
        self.next().map(u8::from_le_bytes)
    }

    /// Returns a number of two bytes.
    pub fn short(&mut self) -> Result<u16, String> {
        self.next().map(u16::from_le_bytes)
    }

    /// Returns a number of four bytes.
    pub fn number(&mut self) -> Result<u32, String> {
        self.next().map(u32::from_le_bytes)
    }

    /// Returns a number of four bytes that can be below 0.
    pub fn signed(&mut self) -> Result<i32, String> {
        self.next().map(i32::from_le_bytes)
    }

    /// Returns a number of eight bytes.
    pub fn long(&mut self) -> Result<u64, String> {
        self.next().map(u64::from_le_bytes)
    }

    /// Returns a number with a point.
    pub fn float(&mut self) -> Result<f32, String> {
        let number = self.next().map(f32::from_le_bytes)?;
        let is_fine = number.is_finite();
        is_fine
            .then_some(number)
            .ok_or_else(|| "a number in it is infinite or none".to_owned())
    }

    /// Returns some numbers with a point.
    pub fn floats<const COUNT: usize>(&mut self) -> Result<[f32; COUNT], String> {
        let mut floats = [0.0; COUNT];
        for float in &mut floats {
            *float = self.float()?;
        }
        Ok(floats)
    }

    /// Returns a number of four bytes that is 0 or 1.
    pub fn flag(&mut self) -> Result<bool, String> {
        match self.number()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("it has {other} where only 0 or 1 can be")),
        }
    }

    /// Returns how many things follow. Each of them has at least one byte.
    pub fn count(&mut self) -> Result<usize, String> {
        let count = self.signed()?;
        let fits = usize::try_from(count)
            .ok()
            .filter(|count| *count <= self.left());
        fits.ok_or_else(|| format!("it says that {count} things follow, which it has no room for"))
    }

    /// Returns a text. The engine writes how long it is with the 0 at its end. That is below 0 if each letter has two bytes.
    pub fn text(&mut self) -> Result<String, String> {
        let length = self.signed()?;
        let size = length.unsigned_abs() as usize;
        let mut text = if length < 0 {
            let (letters, _) = self.take(size.checked_mul(2).ok_or(SHORT)?)?.as_chunks();
            let letters: Vec<_> = letters
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16(&letters).map_err(|_| ILLEGIBLE)?
        } else {
            str::from_utf8(self.take(size)?)
                .map_err(|_| ILLEGIBLE)?
                .to_owned()
        };
        if size > 0 && text.pop() != Some('\0') {
            return Err(ILLEGIBLE.to_owned());
        }
        Ok(text)
    }
}
