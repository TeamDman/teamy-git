//! Read the class structure needed for raw comparisons. Unknown attributes
//! stay opaque and therefore can never be discarded by the line-table proof.
use super::class_reader::Reader;
use super::constant_pool::Pool;
use super::descriptor;
use super::method_code::Code;
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use std::collections::BTreeMap;

const MAX_CLASS: usize = 8 * 1024 * 1024;
const MAX_METADATA: usize = 8 * 1024 * 1024;
const MAX_MEMBERS: u16 = 8192;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Member {
    pub name: String,
    pub descriptor: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Declaration {
    pub flags: u16,
    pub signature: Option<String>,
    pub exceptions: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ClassDeclaration {
    pub name: String,
    pub parent: Option<String>,
    pub interfaces: Vec<String>,
    pub declaration: Declaration,
}

#[derive(Debug)]
pub(super) struct Method<'a> {
    pub declaration: Declaration,
    pub code: Option<Code<'a>>,
    pub raw: &'a [u8],
    pub offset: usize,
}

#[derive(Debug)]
pub(super) struct ClassFile<'a> {
    pub bytes: &'a [u8],
    pub major: u16,
    pub minor: u16,
    pub pool: Pool<'a>,
    pub class: ClassDeclaration,
    pub fields: BTreeMap<Member, Declaration>,
    pub methods: BTreeMap<Member, Method<'a>>,
}

// The same long symbol can be referenced thousands of times. Bound
// decoded, owned metadata separately from the input's byte length.
#[derive(Debug)]
pub(super) struct Budget(usize);

impl Budget {
    pub fn charge(&mut self, bytes: usize) -> Result<()> {
        self.0 = self
            .0
            .checked_sub(bytes)
            .ok_or_else(|| eyre!("Class metadata exceeds 8 MiB"))?;
        Ok(())
    }

    fn symbol(&mut self, value: &str) -> Result<String> {
        self.charge(value.len() + size_of::<String>())?;
        ensure!(
            !value.chars().any(char::is_control),
            "Unsupported control character in JVM symbol"
        );
        Ok(value.into())
    }

    fn class(&mut self, pool: &Pool, index: u16) -> Result<String> {
        let name = self.symbol(pool.class(index)?)?;
        descriptor::class_name(&name)?;
        Ok(name)
    }

    fn classes(&mut self, pool: &Pool, input: &mut Reader) -> Result<Vec<String>> {
        (0..input.u2()?)
            .map(|_| self.class(pool, input.u2()?))
            .collect()
    }

    fn member(
        &mut self,
        pool: &Pool,
        input: &mut Reader,
        method: bool,
    ) -> Result<(Member, Declaration)> {
        let declaration = Declaration::new(input.u2()?);
        let name = self.symbol(pool.utf8(input.u2()?)?)?;
        let descriptor = self.symbol(pool.utf8(input.u2()?)?)?;
        descriptor::member(&name, &descriptor, method, declaration.flags & 8 != 0)?;
        Ok((Member { name, descriptor }, declaration))
    }
}

impl Declaration {
    fn new(flags: u16) -> Self {
        Self {
            flags,
            signature: None,
            exceptions: Vec::new(),
        }
    }

    fn attributes<'a>(
        &mut self,
        pool: &Pool,
        input: &mut Reader<'a>,
        budget: &mut Budget,
        method: bool,
    ) -> Result<Option<Code<'a>>> {
        let mut code = None;
        let mut has_exceptions = false;
        for _ in 0..input.u2()? {
            let name = pool.utf8(input.u2()?)?;
            let mut attr = input.block()?;
            match name {
                "Signature" => {
                    ensure!(self.signature.is_none(), "Duplicate Signature attribute");
                    self.signature = Some(budget.symbol(pool.utf8(attr.u2()?)?)?);
                    attr.finish()?;
                }
                "Exceptions" => {
                    ensure!(method && !has_exceptions, "Invalid Exceptions attribute");
                    has_exceptions = true;
                    self.exceptions = budget.classes(pool, &mut attr)?;
                    attr.finish()?;
                }
                "Code" => {
                    ensure!(method && code.is_none(), "Invalid Code attribute");
                    code = Some(Code::read(attr, pool, budget)?);
                }
                "LineNumberTable" => {
                    eyre::bail!("LineNumberTable outside Code");
                }
                _ => {}
            }
        }
        if method {
            let native_or_abstract = self.flags & 0x0500 != 0;
            ensure!(
                code.is_some() != native_or_abstract,
                "Unexpected or missing method body"
            );
        }
        Ok(code)
    }
}

impl<'a> ClassFile<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_CLASS, "Class exceeds 8 MiB");
        let mut input = Reader::new(bytes);
        ensure!(input.u4()? == 0xcafe_babe, "Missing class file magic");
        let minor = input.u2()?;
        let major = input.u2()?;
        ensure!(
            (45..=71).contains(&major),
            "Unsupported class version {major}.{minor}"
        );
        let pool = Pool::read(&mut input)?;
        let mut budget = Budget(MAX_METADATA);
        let mut declaration = Declaration::new(input.u2()?);
        let name = budget.class(&pool, input.u2()?)?;
        let parent = match input.u2()? {
            0 => {
                ensure!(
                    name == "java/lang/Object" || declaration.flags & 0x8000 != 0,
                    "Missing class superclass"
                );
                None
            }
            index => Some(budget.class(&pool, index)?),
        };
        let interfaces = budget.classes(&pool, &mut input)?;
        let mut fields = BTreeMap::new();
        let count = input.u2()?;
        ensure!(count <= MAX_MEMBERS, "Class exceeds {MAX_MEMBERS} fields");
        for _ in 0..count {
            let (key, mut field) = budget.member(&pool, &mut input, false)?;
            field.attributes(&pool, &mut input, &mut budget, false)?;
            ensure!(fields.insert(key, field).is_none(), "Duplicate class field");
        }
        let mut methods = BTreeMap::new();
        let count = input.u2()?;
        ensure!(count <= MAX_MEMBERS, "Class exceeds {MAX_MEMBERS} methods");
        for _ in 0..count {
            let offset = input.position();
            let (key, mut method) = budget.member(&pool, &mut input, true)?;
            let code = method.attributes(&pool, &mut input, &mut budget, true)?;
            let raw = &bytes[offset..input.position()];
            let value = Method {
                declaration: method,
                code,
                raw,
                offset,
            };
            ensure!(
                methods.insert(key, value).is_none(),
                "Duplicate method name and descriptor"
            );
        }
        declaration.attributes(&pool, &mut input, &mut budget, false)?;
        input.finish()?;
        let class = ClassDeclaration {
            name,
            parent,
            interfaces,
            declaration,
        };
        Ok(Self {
            bytes,
            major,
            minor,
            pool,
            class,
            fields,
            methods,
        })
    }
}
