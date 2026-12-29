//! The settings of an object of the engine, each with its name and its type.

use super::bytes::Bytes;
use super::package::Package;

/// The name after the last setting.
const END: &str = "None";

/// The type of a setting that has settings itself, or only numbers.
const STRUCT: &str = "StructProperty";

/// The type of a setting that is a list.
const LIST: &str = "ArrayProperty";

/// The type of a setting that is a text.
const TEXT: &str = "StrProperty";

/// The type of a switch, which is on or off.
const SWITCH: &str = "BoolProperty";

/// The length of the number that names a struct, and of the one that a setting can have.
const NUMBER: usize = 16;

/// What the engine writes before a setting.
#[derive(Debug, Clone)]
struct Tag {
    /// Its name. If there are several with the same name, the others have their number in brackets.
    name: String,
    /// Its type.
    kind: String,
    /// The type of what is in it, if it is a list.
    inner: String,
    /// How many bytes it has.
    size: usize,
    /// Whether it is on, if it is a switch. The engine writes that before the setting, which has no bytes then.
    is_on: bool,
}

/// Settings of an object, or of a part of it. A setting that is missing has the usual value of its class.
#[derive(Debug, Clone)]
pub struct Values<'a> {
    /// The file that they are from, which has the names.
    package: &'a Package,
    /// All settings with their content.
    all: Vec<(Tag, Bytes<'a>)>,
}

impl Tag {
    /// Reads what is before a setting, unless there is none any more.
    fn read(package: &Package, bytes: &mut Bytes) -> Result<Option<Self>, String> {
        let name = package.name(bytes)?;
        if name == END {
            return Ok(None);
        }
        let kind = package.name(bytes)?;
        let [size, place] = [bytes.number()?, bytes.number()?];
        let mut inner = String::new();
        let mut is_on = false;
        match kind.as_str() {
            STRUCT => {
                package.name(bytes)?;
                bytes.take(NUMBER)?;
            }
            SWITCH => is_on = bytes.byte()? != 0,
            LIST | "ByteProperty" | "EnumProperty" | "SetProperty" => {
                inner = package.name(bytes)?
            }
            "MapProperty" => {
                package.name(bytes)?;
                package.name(bytes)?;
            }
            _ => {}
        }
        if bytes.byte()? != 0 {
            bytes.take(NUMBER)?;
        }
        Ok(Some(Self {
            name: if place == 0 {
                name
            } else {
                format!("{name}[{place}]")
            },
            kind,
            inner,
            size: size as usize,
            is_on,
        }))
    }
}

impl<'a> Values<'a> {
    /// Reads settings up to the end of their list.
    pub fn read(package: &'a Package, bytes: &mut Bytes<'a>) -> Result<Self, String> {
        let mut all = Vec::new();
        while let Some(tag) = Tag::read(package, bytes)? {
            let content = Bytes::new(bytes.take(tag.size)?);
            all.push((tag, content));
        }
        Ok(Self { package, all })
    }

    /// Reads the setting with a name, if it is there. It must have one of these types, and nothing of it may be left. What reads it gets its
    /// type, or the type of what is in it if it is a list.
    fn get<T>(
        &self,
        name: &str,
        kinds: &[&str],
        read: impl FnOnce(&mut Bytes<'a>, &str) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let Some((tag, content)) = self.all.iter().find(|(tag, _)| tag.name == name) else {
            return Ok(None);
        };
        if !kinds.contains(&tag.kind.as_str()) {
            return Err(format!("{name} has the unknown type {}", tag.kind));
        }
        let mut content = *content;
        let kind = if tag.kind == LIST {
            &tag.inner
        } else {
            &tag.kind
        };
        let found = read(&mut content, kind).map_err(|reason| format!("{name}: {reason}"))?;
        let is_whole = content.left() == 0;
        is_whole
            .then_some(Some(found))
            .ok_or_else(|| format!("{name} has more in it than AimPort knows"))
    }

    /// Returns a number, if it is there.
    pub fn number(&self, name: &str) -> Result<Option<f64>, String> {
        self.get(name, &["FloatProperty"], |content, _| {
            content.float().map(f64::from)
        })
    }

    /// Returns a whole number, if it is there.
    pub fn whole(&self, name: &str) -> Result<Option<i32>, String> {
        self.get(name, &["IntProperty"], |content, _| content.signed())
    }

    /// Returns some numbers that belong together, such as the parts of a place, if they are there.
    pub fn numbers<const COUNT: usize>(&self, name: &str) -> Result<Option<[f64; COUNT]>, String> {
        let numbers = self.get(name, &[STRUCT], |content, _| content.floats())?;
        Ok(numbers.map(|numbers| numbers.map(f64::from)))
    }

    /// Returns a text, a name or the name of a choice, if it is there.
    pub fn text(&self, name: &str) -> Result<Option<String>, String> {
        let kinds = [TEXT, "NameProperty", "EnumProperty", "ByteProperty"];
        self.get(name, &kinds, |content, kind| {
            if kind == TEXT {
                content.text()
            } else {
                self.package.name(content)
            }
        })
    }

    /// Returns the path of an object that the game only loads when it needs it, if it is there.
    pub fn path(&self, name: &str) -> Result<Option<String>, String> {
        self.get(name, &["SoftObjectProperty"], |content, _| {
            let path = self.package.name(content)?;
            content.text().map(|_| path)
        })
    }

    /// Returns the number of an object, if there is one.
    pub fn object(&self, name: &str) -> Result<Option<i32>, String> {
        let number = self.get(name, &["ObjectProperty"], |content, _| content.signed())?;
        Ok(number.filter(|number| *number != 0))
    }

    /// Returns the numbers of all objects in a list, which is empty if it is not there.
    pub fn objects(&self, name: &str) -> Result<Vec<i32>, String> {
        let all = self.get(name, &[LIST], |content, kind| match kind {
            "ObjectProperty" => (0..content.count()?).map(|_| content.signed()).collect(),
            other => Err(format!("it is a list of {other}")),
        })?;
        Ok(all.unwrap_or_default())
    }

    /// Returns the settings inside of a setting, if it is there.
    pub fn inside(&self, name: &str) -> Result<Option<Self>, String> {
        self.get(name, &[STRUCT], |content, _| {
            Self::read(self.package, content)
        })
    }

    /// Returns the settings of all parts of a list, which is empty if it is not there. Before the first part, there is a tag for all of them.
    pub fn parts(&self, name: &str) -> Result<Vec<Self>, String> {
        let parts = self.get(name, &[LIST], |content, kind| {
            if kind != STRUCT {
                return Err(format!("it is a list of {kind}"));
            }
            let count = content.count()?;
            Tag::read(self.package, content)?;
            (0..count)
                .map(|_| Self::read(self.package, content))
                .collect()
        })?;
        Ok(parts.unwrap_or_default())
    }

    /// Tells whether a switch is on, if it is there.
    pub fn switch(&self, name: &str) -> Option<bool> {
        let mut switches = self
            .all
            .iter()
            .map(|(tag, _)| tag)
            .filter(|tag| tag.kind == SWITCH);
        switches.find(|tag| tag.name == name).map(|tag| tag.is_on)
    }

    /// Returns the names of all settings.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|(tag, _)| tag.name.as_str())
    }
}
