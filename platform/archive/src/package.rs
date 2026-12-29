//! A file with objects of the engine (docs/porting-followup.md, C-110).
//!
//! It has two parts. The first one (`.uasset`) has the names, the list of the objects of other files that it uses, and the list of its own objects.
//! The second one (`.uexp`) has their content, and continues the count of the bytes of the first one.

use super::bytes::Bytes;
use super::values::Values;

/// The first number of each file.
const MARK: u32 = 0x9E2A_83C1;

/// The way in which the engine 4 writes the head of its files.
const FORMAT: i32 = -7;

/// The flag of files without what only the editor of the engine needs. All files of a finished game have it.
const FINISHED: u32 = 0x8000_0000;

/// The flag of files whose settings have no names.
const NAMELESS: u32 = 0x2000;

/// The length of an entry in the list of the versions of single parts of the engine.
const VERSION: usize = 16 + 4;

/// The length of the number that an object can have after its settings.
const NUMBER: usize = 16;

/// The length of an entry in the list of the own objects.
const OWN: usize = 104;

/// The length of an entry in the list of the objects of other files.
const FOREIGN: usize = 28;

/// A file with objects.
#[derive(Debug)]
pub struct Package {
    /// The names that its objects use.
    names: Vec<String>,
    /// The objects of other files that it uses.
    foreign: Vec<Foreign>,
    /// Its own objects.
    own: Vec<Own>,
    /// All bytes of both parts.
    content: Vec<u8>,
}

/// An object of another file.
#[derive(Debug)]
struct Foreign {
    /// Its name.
    name: String,
    /// The name of its class.
    class: String,
    /// The number of the object that has it, as [`Package::name_of`] takes it.
    owner: i32,
}

/// An object of the file.
#[derive(Debug)]
struct Own {
    /// Its name.
    name: String,
    /// The number of its class, as [`Package::name_of`] takes it.
    class: i32,
    /// Where it begins.
    start: usize,
    /// How many bytes it has.
    size: usize,
}

/// An object of a file that has been read.
#[derive(Debug, Clone)]
pub struct Object<'a> {
    /// Its settings.
    pub values: Values<'a>,
    /// What follows after them.
    left: Bytes<'a>,
}

impl<'a> Object<'a> {
    /// Returns what each class writes in its own way after its settings. Before that, an object can have a number that names it.
    pub fn rest(&self) -> Result<Bytes<'a>, String> {
        let mut rest = self.left;
        if rest.flag()? {
            rest.take(NUMBER)?;
        }
        Ok(rest)
    }
}

/// How many things a list has, and where it begins.
fn list(head: &mut Bytes) -> Result<[usize; 2], String> {
    let numbers = [head.number()?, head.number()?];
    Ok(numbers.map(|number| number as usize))
}

impl Package {
    /// Reads both parts of a file.
    pub fn read([first, second]: [Vec<u8>; 2]) -> Result<Self, String> {
        let mut package = Self {
            names: Vec::new(),
            foreign: Vec::new(),
            own: Vec::new(),
            content: [first, second].concat(),
        };
        let content = std::mem::take(&mut package.content);
        package.read_lists(&content)?;
        package.content = content;
        Ok(package)
    }

    /// Reads the head and all lists.
    fn read_lists(&mut self, content: &[u8]) -> Result<(), String> {
        let head = &mut Bytes::new(content);
        if head.number()? != MARK {
            return Err("it is no file of the engine".to_owned());
        }
        let format = head.signed()?;
        if format != FORMAT {
            return Err(format!(
                "it has the format {format} of the engine, and AimPort only knows {FORMAT}"
            ));
        }
        head.take(4 + 4 + 4)?;
        let versions = head.count()?;
        head.take(versions * VERSION + 4)?;
        head.text()?;
        let flags = head.number()?;
        if flags & FINISHED == 0 || flags & NAMELESS != 0 {
            return Err(format!(
                "AimPort does not know files with the flags {flags:#x}"
            ));
        }
        let names = list(head)?;
        list(head)?;
        let own = list(head)?;
        let foreign = list(head)?;
        self.read_names(content, names)?;
        self.read_foreign(content, foreign)?;
        self.read_own(content, own)
    }

    /// Reads the names.
    fn read_names(&mut self, content: &[u8], [count, start]: [usize; 2]) -> Result<(), String> {
        let mut names = Bytes::at(content, start)?;
        for _ in 0..count {
            self.names.push(names.text()?);
            names.take(4)?;
        }
        Ok(())
    }

    /// Reads the list of the objects of other files.
    fn read_foreign(&mut self, content: &[u8], [count, start]: [usize; 2]) -> Result<(), String> {
        let mut list = Bytes::at(content, start)?;
        for _ in 0..count {
            let mut entry = Bytes::new(list.take(FOREIGN)?);
            entry.take(8)?;
            let class = self.name(&mut entry)?;
            let owner = entry.signed()?;
            let name = self.name(&mut entry)?;
            self.foreign.push(Foreign { name, class, owner });
        }
        Ok(())
    }

    /// Reads the list of the own objects.
    fn read_own(&mut self, content: &[u8], [count, start]: [usize; 2]) -> Result<(), String> {
        let mut list = Bytes::at(content, start)?;
        for _ in 0..count {
            let mut entry = Bytes::new(list.take(OWN)?);
            let class = entry.signed()?;
            entry.take(4 + 4 + 4)?;
            let name = self.name(&mut entry)?;
            entry.take(4)?;
            let [size, start] = [entry.long()?, entry.long()?].map(usize::try_from);
            let (Ok(size), Ok(start)) = (size, start) else {
                return Err(format!("{name} is longer than any file"));
            };
            self.own.push(Own {
                name,
                class,
                start,
                size,
            });
        }
        Ok(())
    }

    /// Reads a name: the number of its text, and a number that it ends with if that is not 0.
    pub fn name(&self, bytes: &mut Bytes) -> Result<String, String> {
        let [text, number] = [bytes.number()?, bytes.number()?];
        let text = self
            .names
            .get(text as usize)
            .ok_or("it uses a name that it does not have")?;
        Ok(match number {
            0 => text.clone(),
            number => format!("{text}_{}", number - 1),
        })
    }

    /// Returns the name of an object by its number. Those of the file count from 1 on, and those of other files from -1 on down.
    pub fn name_of(&self, number: i32) -> Option<&str> {
        let index = number.unsigned_abs() as usize;
        let index = index.checked_sub(1)?;
        if number > 0 {
            self.own.get(index).map(|own| own.name.as_str())
        } else {
            self.foreign.get(index).map(|foreign| foreign.name.as_str())
        }
    }

    /// Returns the path of the file that has an object of another file.
    pub fn file_of(&self, number: i32) -> Option<&str> {
        let index = usize::try_from(number.checked_neg()?)
            .ok()?
            .checked_sub(1)?;
        self.name_of(self.foreign.get(index)?.owner)
    }

    /// Returns the paths of all other files that have an object of a class that the file uses.
    pub fn foreign_of(&self, class: &str) -> Vec<String> {
        let foreign = self.foreign.iter().filter(|foreign| foreign.class == class);
        let files = foreign.filter_map(|foreign| self.name_of(foreign.owner));
        files.map(str::to_owned).collect()
    }

    /// Returns the numbers of all own objects of a class.
    pub fn all_of(&self, class: &str) -> impl Iterator<Item = i32> {
        let own = (1..).zip(&self.own);
        own.filter(move |(_, own)| self.name_of(own.class) == Some(class))
            .map(|(number, _)| number)
    }

    /// Reads the only object of a class.
    pub fn only(&self, class: &str) -> Result<Object<'_>, String> {
        let mut all = self.all_of(class);
        let first = all.next().filter(|_| all.next().is_none());
        self.object(
            first.ok_or_else(|| format!("it does not have one object of the class {class}"))?,
        )
    }

    /// Reads the only object whose name begins with a text.
    pub fn begins(&self, start: &str) -> Result<Object<'_>, String> {
        let own = (1..).zip(&self.own);
        let mut own = own.filter(|(_, own)| own.name.starts_with(start));
        let first = own.next().filter(|_| own.next().is_none());
        let (number, _) = first
            .ok_or_else(|| format!("it does not have one object whose name begins with {start}"))?;
        self.object(number)
    }

    /// Reads the own object with a number.
    pub fn object(&self, number: i32) -> Result<Object<'_>, String> {
        let index = usize::try_from(number)
            .ok()
            .and_then(|number| number.checked_sub(1));
        let own = index
            .and_then(|index| self.own.get(index))
            .ok_or("it uses an object that it does not have")?;
        let mut rest = Bytes::new(Bytes::at(&self.content, own.start)?.take(own.size)?);
        let values =
            Values::read(self, &mut rest).map_err(|reason| format!("{}: {reason}", own.name))?;
        Ok(Object { values, left: rest })
    }
}
