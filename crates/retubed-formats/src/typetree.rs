use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

const ALIGN_FLAG: i32 = 0x4000;
const MAX_LIST: usize = 10_000_000;
const MAX_OBJECT: usize = 512 << 20;

/// Unity's built-in common string table referenced when bit 31 is set in a TypeTree offset.
pub fn common_string(off: u32) -> Option<&'static str> {
    match off {
        0 => Some("AABB"),
        5 => Some("AnimationClip"),
        19 => Some("AnimationCurve"),
        34 => Some("AnimationState"),
        49 => Some("Array"),
        55 => Some("Base"),
        60 => Some("BitField"),
        69 => Some("bitset"),
        76 => Some("bool"),
        81 => Some("char"),
        86 => Some("ColorRGBA"),
        96 => Some("Component"),
        106 => Some("data"),
        111 => Some("deque"),
        117 => Some("double"),
        124 => Some("dynamic_array"),
        138 => Some("FastPropertyName"),
        155 => Some("first"),
        161 => Some("float"),
        167 => Some("Font"),
        172 => Some("GameObject"),
        183 => Some("Generic Mono"),
        196 => Some("GradientNEW"),
        208 => Some("GUID"),
        213 => Some("GUIStyle"),
        222 => Some("int"),
        226 => Some("list"),
        231 => Some("long long"),
        241 => Some("map"),
        245 => Some("Matrix4x4f"),
        256 => Some("MdFour"),
        263 => Some("MonoBehaviour"),
        277 => Some("MonoScript"),
        288 => Some("m_ByteSize"),
        299 => Some("m_Curve"),
        307 => Some("m_EditorClassIdentifier"),
        331 => Some("m_EditorHideFlags"),
        349 => Some("m_Enabled"),
        359 => Some("m_ExtensionPtr"),
        374 => Some("m_GameObject"),
        387 => Some("m_Index"),
        395 => Some("m_IsArray"),
        405 => Some("m_IsStatic"),
        416 => Some("m_MetaFlag"),
        427 => Some("m_Name"),
        434 => Some("m_ObjectHideFlags"),
        452 => Some("m_PrefabInternal"),
        469 => Some("m_PrefabParentObject"),
        490 => Some("m_Script"),
        499 => Some("m_StaticEditorFlags"),
        519 => Some("m_Type"),
        526 => Some("m_Version"),
        536 => Some("Object"),
        543 => Some("pair"),
        548 => Some("PPtr<Component>"),
        564 => Some("PPtr<GameObject>"),
        581 => Some("PPtr<Material>"),
        596 => Some("PPtr<MonoBehaviour>"),
        616 => Some("PPtr<MonoScript>"),
        633 => Some("PPtr<Object>"),
        646 => Some("PPtr<Prefab>"),
        659 => Some("PPtr<Sprite>"),
        672 => Some("PPtr<TextAsset>"),
        688 => Some("PPtr<Texture>"),
        702 => Some("PPtr<Texture2D>"),
        718 => Some("PPtr<Transform>"),
        734 => Some("Prefab"),
        741 => Some("Quaternionf"),
        753 => Some("Rectf"),
        759 => Some("RectInt"),
        767 => Some("RectOffset"),
        778 => Some("second"),
        785 => Some("set"),
        789 => Some("short"),
        795 => Some("size"),
        800 => Some("SInt16"),
        807 => Some("SInt32"),
        814 => Some("SInt64"),
        821 => Some("SInt8"),
        827 => Some("staticvector"),
        840 => Some("string"),
        847 => Some("TextAsset"),
        857 => Some("TextMesh"),
        866 => Some("Texture"),
        874 => Some("Texture2D"),
        884 => Some("Transform"),
        894 => Some("TypelessData"),
        907 => Some("UInt16"),
        914 => Some("UInt32"),
        921 => Some("UInt64"),
        928 => Some("UInt8"),
        934 => Some("unsigned int"),
        947 => Some("unsigned long long"),
        966 => Some("unsigned short"),
        981 => Some("vector"),
        988 => Some("Vector2f"),
        997 => Some("Vector3f"),
        1006 => Some("Vector4f"),
        1015 => Some("m_ScriptingClassIdentifier"),
        1042 => Some("Gradient"),
        1051 => Some("Type*"),
        1057 => Some("int2_storage"),
        1070 => Some("int3_storage"),
        1083 => Some("BoundsInt"),
        1093 => Some("m_CorrespondingSourceObject"),
        1121 => Some("m_PrefabInstance"),
        1138 => Some("m_PrefabAsset"),
        1152 => Some("FileSize"),
        1161 => Some("Hash128"),
        1169 => Some("RenderingLayerMask"),
        1188 => Some("fixed_array"),
        1200 => Some("EntityId"),
        1209 => Some("LoadableObjectId"),
        1226 => Some("LoadableSceneId"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimKind {
    Bool,
    I8,
    U8,
    Char,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
}

impl PrimKind {
    fn from_type_name(t: &str) -> Option<Self> {
        Some(match t {
            "bool" => Self::Bool,
            "SInt8" => Self::I8,
            "UInt8" => Self::U8,
            "char" => Self::Char,
            "SInt16" | "short" => Self::I16,
            "UInt16" | "unsigned short" => Self::U16,
            "SInt32" | "int" | "Type*" => Self::I32,
            "UInt32" | "unsigned int" => Self::U32,
            "SInt64" | "long long" => Self::I64,
            "UInt64" | "unsigned long long" | "FileSize" => Self::U64,
            "float" => Self::F32,
            "double" => Self::F64,
            _ => return None,
        })
    }

    fn width(self) -> usize {
        match self {
            Self::Bool | Self::I8 | Self::U8 | Self::Char => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::I64 | Self::U64 | Self::F64 => 8,
        }
    }

    fn is_byte(self) -> bool {
        matches!(self, Self::U8 | Self::Char)
    }
}

#[derive(Debug, Clone)]
pub enum TNodeKind {
    Prim(PrimKind),
    String,
    TypelessData,
    Array {
        elem: Box<TNode>,
        elem_prim: Option<PrimKind>,
    },
    Struct,
}

#[derive(Debug, Clone)]
pub struct TNode {
    pub type_name: String,
    pub name: String,
    pub level: u8,
    pub size: i32,
    pub flags: i32,
    pub align: bool,
    pub min_size: usize,
    pub kind: TNodeKind,
    pub children: Vec<TNode>,
}

impl TNode {
    pub fn prepare(&mut self) -> Result<()> {
        let mut align = (self.flags & ALIGN_FLAG) != 0;
        let kind = if let Some(pk) = PrimKind::from_type_name(&self.type_name) {
            TNodeKind::Prim(pk)
        } else if self.type_name == "string" {
            if self
                .children
                .first()
                .map_or(false, |c| (c.flags & ALIGN_FLAG) != 0)
            {
                align = true;
            }
            TNodeKind::String
        } else if self.type_name == "TypelessData" {
            TNodeKind::TypelessData
        } else if self
            .children
            .first()
            .map_or(false, |c| c.type_name == "Array")
        {
            let arr = &mut self.children[0];
            if (arr.flags & ALIGN_FLAG) != 0 {
                align = true;
            }
            if arr.children.len() < 2 {
                bail!("damaged type tree: Array node has fewer than 2 children");
            }
            let mut elem = arr.children[1].clone();
            elem.prepare()?;
            let elem_prim = if elem.children.is_empty() {
                PrimKind::from_type_name(&elem.type_name)
            } else {
                None
            };
            TNodeKind::Array {
                elem: Box::new(elem),
                elem_prim,
            }
        } else {
            TNodeKind::Struct
        };

        for c in &mut self.children {
            c.prepare()?;
        }

        self.align = align;
        self.min_size = match &kind {
            TNodeKind::Prim(pk) => pk.width(),
            TNodeKind::String | TNodeKind::TypelessData | TNodeKind::Array { .. } => 4,
            TNodeKind::Struct => self.children.iter().map(|c| c.min_size).sum(),
        };
        self.kind = kind;
        Ok(())
    }
}

/// Dynamic serialized value matching Unity's TypeTree representation.
#[derive(Debug, Clone, PartialEq)]
pub enum TValue {
    Bool(bool),
    I8(i8),
    U8(u8),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Str(String),
    Bytes(Vec<u8>),
    Array(Vec<TValue>),
    Struct(Vec<(String, TValue)>),
}

impl TValue {
    pub fn as_struct(&self) -> Option<&[(String, TValue)]> {
        match self {
            Self::Struct(fs) => Some(fs),
            _ => None,
        }
    }

    pub fn field(&self, name: &str) -> Option<&TValue> {
        match self {
            Self::Struct(fs) => fs.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn field_mut(&mut self, name: &str) -> Option<&mut TValue> {
        match self {
            Self::Struct(fs) => fs.iter_mut().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn set_field(&mut self, name: &str, val: TValue) -> bool {
        if let Self::Struct(fs) = self {
            if let Some((_, slot)) = fs.iter_mut().find(|(k, _)| k == name) {
                *slot = val;
                return true;
            }
        }
        false
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(b) => Some(b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[TValue]> {
        match self {
            Self::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<TValue>> {
        match self {
            Self::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::U8(x) => Some(*x != 0),
            Self::I8(x) => Some(*x != 0),
            Self::I32(x) => Some(*x != 0),
            Self::U32(x) => Some(*x != 0),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::I32(v) => Some(*v),
            Self::U32(v) => i32::try_from(*v).ok(),
            Self::I16(v) => Some(*v as i32),
            Self::U16(v) => Some(*v as i32),
            Self::I8(v) => Some(*v as i32),
            Self::U8(v) => Some(*v as i32),
            Self::I64(v) => i32::try_from(*v).ok(),
            Self::U64(v) => i32::try_from(*v).ok(),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Self::U32(v) => Some(*v),
            Self::I32(v) => u32::try_from(*v).ok(),
            Self::U16(v) => Some(*v as u32),
            Self::U8(v) => Some(*v as u32),
            Self::U64(v) => u32::try_from(*v).ok(),
            Self::I64(v) => u32::try_from(*v).ok(),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::I64(v) => Some(*v),
            Self::U64(v) => i64::try_from(*v).ok(),
            Self::I32(v) => Some(*v as i64),
            Self::U32(v) => Some(*v as i64),
            Self::I16(v) => Some(*v as i64),
            Self::U16(v) => Some(*v as i64),
            Self::I8(v) => Some(*v as i64),
            Self::U8(v) => Some(*v as i64),
            _ => None,
        }
    }
}

fn rd_i16_e(b: &[u8], p: &mut usize, little: bool) -> Result<i16> {
    let s = b.get(*p..*p + 2).context("i16 EOF")?;
    *p += 2;
    Ok(if little {
        i16::from_le_bytes([s[0], s[1]])
    } else {
        i16::from_be_bytes([s[0], s[1]])
    })
}

fn rd_u16_e(b: &[u8], p: &mut usize, little: bool) -> Result<u16> {
    let s = b.get(*p..*p + 2).context("u16 EOF")?;
    *p += 2;
    Ok(if little {
        u16::from_le_bytes([s[0], s[1]])
    } else {
        u16::from_be_bytes([s[0], s[1]])
    })
}

fn rd_i32_e(b: &[u8], p: &mut usize, little: bool) -> Result<i32> {
    let s = b.get(*p..*p + 4).context("i32 EOF")?;
    *p += 4;
    Ok(if little {
        i32::from_le_bytes([s[0], s[1], s[2], s[3]])
    } else {
        i32::from_be_bytes([s[0], s[1], s[2], s[3]])
    })
}

fn rd_u32_e(b: &[u8], p: &mut usize, little: bool) -> Result<u32> {
    let s = b.get(*p..*p + 4).context("u32 EOF")?;
    *p += 4;
    Ok(if little {
        u32::from_le_bytes([s[0], s[1], s[2], s[3]])
    } else {
        u32::from_be_bytes([s[0], s[1], s[2], s[3]])
    })
}

fn rd_i64_e(b: &[u8], p: &mut usize, little: bool) -> Result<i64> {
    let s = b.get(*p..*p + 8).context("i64 EOF")?;
    *p += 8;
    Ok(if little {
        i64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
    } else {
        i64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
    })
}

fn rd_u64_e(b: &[u8], p: &mut usize, little: bool) -> Result<u64> {
    let s = b.get(*p..*p + 8).context("u64 EOF")?;
    *p += 8;
    Ok(if little {
        u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
    } else {
        u64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
    })
}

fn wr_i16_e(out: &mut Vec<u8>, v: i16, little: bool) {
    if little {
        out.extend_from_slice(&v.to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn wr_u16_e(out: &mut Vec<u8>, v: u16, little: bool) {
    if little {
        out.extend_from_slice(&v.to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn wr_i32_e(out: &mut Vec<u8>, v: i32, little: bool) {
    if little {
        out.extend_from_slice(&v.to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn wr_u32_e(out: &mut Vec<u8>, v: u32, little: bool) {
    if little {
        out.extend_from_slice(&v.to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn wr_i64_e(out: &mut Vec<u8>, v: i64, little: bool) {
    if little {
        out.extend_from_slice(&v.to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn wr_u64_e(out: &mut Vec<u8>, v: u64, little: bool) {
    if little {
        out.extend_from_slice(&v.to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn rd_cstr_limit(b: &[u8], p: &mut usize, limit: usize) -> Result<String> {
    let end = (*p + limit).min(b.len());
    let slice = b.get(*p..end).context("cstr out of bounds")?;
    let rel = slice
        .iter()
        .position(|&x| x == 0)
        .context("unterminated cstr")?;
    let s = String::from_utf8_lossy(&slice[..rel]).into_owned();
    *p += rel + 1;
    Ok(s)
}

fn tstr(strs: &[u8], off: u32) -> String {
    if (off & 0x8000_0000) != 0 {
        let idx = off & 0x7FFF_FFFF;
        return common_string(idx)
            .map(str::to_string)
            .unwrap_or_else(|| format!("?{idx}"));
    }
    let start = off as usize;
    if start >= strs.len() {
        return String::new();
    }
    let slice = &strs[start..];
    let end = slice.iter().position(|&x| x == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

pub fn read_value(node: &TNode, buf: &[u8], p: &mut usize, little: bool) -> Result<TValue> {
    let v = match &node.kind {
        TNodeKind::Prim(pk) => match pk {
            PrimKind::Bool => {
                let x = *buf.get(*p).context("bool EOF")?;
                *p += 1;
                TValue::Bool(x != 0)
            }
            PrimKind::I8 => {
                let x = *buf.get(*p).context("i8 EOF")? as i8;
                *p += 1;
                TValue::I8(x)
            }
            PrimKind::U8 | PrimKind::Char => {
                let x = *buf.get(*p).context("u8 EOF")?;
                *p += 1;
                TValue::U8(x)
            }
            PrimKind::I16 => TValue::I16(rd_i16_e(buf, p, little)?),
            PrimKind::U16 => TValue::U16(rd_u16_e(buf, p, little)?),
            PrimKind::I32 => TValue::I32(rd_i32_e(buf, p, little)?),
            PrimKind::U32 => TValue::U32(rd_u32_e(buf, p, little)?),
            PrimKind::I64 => TValue::I64(rd_i64_e(buf, p, little)?),
            PrimKind::U64 => TValue::U64(rd_u64_e(buf, p, little)?),
            PrimKind::F32 => {
                let s = buf.get(*p..*p + 4).context("f32 EOF")?;
                *p += 4;
                TValue::F32(if little {
                    f32::from_le_bytes([s[0], s[1], s[2], s[3]])
                } else {
                    f32::from_be_bytes([s[0], s[1], s[2], s[3]])
                })
            }
            PrimKind::F64 => {
                let s = buf.get(*p..*p + 8).context("f64 EOF")?;
                *p += 8;
                TValue::F64(if little {
                    f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
                } else {
                    f64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
                })
            }
        },
        TNodeKind::String => {
            let ln = rd_i32_e(buf, p, little)?;
            if ln < 0 || *p + ln as usize > buf.len() {
                bail!("string length out of bounds: {ln}");
            }
            let s = String::from_utf8_lossy(&buf[*p..*p + ln as usize]).into_owned();
            *p += ln as usize;
            TValue::Str(s)
        }
        TNodeKind::TypelessData => {
            let ln = rd_i32_e(buf, p, little)?;
            if ln < 0 || *p + ln as usize > buf.len() {
                bail!("typeless data length out of bounds: {ln}");
            }
            let bytes = buf[*p..*p + ln as usize].to_vec();
            *p += ln as usize;
            TValue::Bytes(bytes)
        }
        TNodeKind::Array { elem, elem_prim } => {
            let cnt = rd_i32_e(buf, p, little)?;
            if cnt < 0 || (cnt as usize) > buf.len() {
                bail!("array length out of bounds: {cnt}");
            }
            let cnt = cnt as usize;
            if cnt > 0 {
                if elem.min_size == 0 {
                    bail!("array of zero-sized elements not supported");
                }
                if cnt.saturating_mul(elem.min_size) > buf.len().saturating_sub(*p) {
                    bail!("array data exceeds buffer bounds");
                }
            }
            if let Some(pk) = elem_prim {
                if pk.is_byte() {
                    let bytes = buf[*p..*p + cnt].to_vec();
                    *p += cnt;
                    TValue::Bytes(bytes)
                } else {
                    if elem.align && pk.width() < 4 {
                        bail!("unsupported aligned primitive array layout");
                    }
                    let mut items = Vec::with_capacity(cnt);
                    for _ in 0..cnt {
                        items.push(read_value(elem, buf, p, little)?);
                    }
                    TValue::Array(items)
                }
            } else {
                let mut items = Vec::with_capacity(cnt);
                for _ in 0..cnt {
                    items.push(read_value(elem, buf, p, little)?);
                }
                TValue::Array(items)
            }
        }
        TNodeKind::Struct => {
            let mut fields = Vec::with_capacity(node.children.len());
            for c in &node.children {
                let val = read_value(c, buf, p, little)?;
                fields.push((c.name.clone(), val));
            }
            TValue::Struct(fields)
        }
    };
    if node.align {
        *p = (*p + 3) & !3;
    }
    Ok(v)
}

pub fn write_value(node: &TNode, val: &TValue, out: &mut Vec<u8>, little: bool) -> Result<()> {
    match &node.kind {
        TNodeKind::Prim(pk) => match pk {
            PrimKind::Bool => {
                let b = val
                    .as_bool()
                    .with_context(|| format!("expected bool for {}", node.name))?;
                out.push(if b { 1 } else { 0 });
            }
            PrimKind::I8 => {
                let v = match val {
                    TValue::I8(x) => *x,
                    TValue::U8(x) => *x as i8,
                    TValue::I32(x) => i8::try_from(*x)?,
                    _ => bail!("expected i8 for {}", node.name),
                };
                out.push(v as u8);
            }
            PrimKind::U8 | PrimKind::Char => {
                let v = match val {
                    TValue::U8(x) => *x,
                    TValue::I8(x) => *x as u8,
                    TValue::I32(x) => u8::try_from(*x)?,
                    TValue::U32(x) => u8::try_from(*x)?,
                    _ => bail!("expected u8 for {}", node.name),
                };
                out.push(v);
            }
            PrimKind::I16 => {
                let v = match val {
                    TValue::I16(x) => *x,
                    TValue::I32(x) => i16::try_from(*x)?,
                    _ => bail!("expected i16 for {}", node.name),
                };
                wr_i16_e(out, v, little);
            }
            PrimKind::U16 => {
                let v = match val {
                    TValue::U16(x) => *x,
                    TValue::U32(x) => u16::try_from(*x)?,
                    TValue::I32(x) => u16::try_from(*x)?,
                    _ => bail!("expected u16 for {}", node.name),
                };
                wr_u16_e(out, v, little);
            }
            PrimKind::I32 => {
                let v = val
                    .as_i32()
                    .with_context(|| format!("expected i32 for {}", node.name))?;
                wr_i32_e(out, v, little);
            }
            PrimKind::U32 => {
                let v = val
                    .as_u32()
                    .with_context(|| format!("expected u32 for {}", node.name))?;
                wr_u32_e(out, v, little);
            }
            PrimKind::I64 => {
                let v = val
                    .as_i64()
                    .with_context(|| format!("expected i64 for {}", node.name))?;
                wr_i64_e(out, v, little);
            }
            PrimKind::U64 => {
                let v = match val {
                    TValue::U64(x) => *x,
                    TValue::I64(x) => u64::try_from(*x)?,
                    TValue::U32(x) => *x as u64,
                    TValue::I32(x) => u64::try_from(*x)?,
                    _ => bail!("expected u64 for {}", node.name),
                };
                wr_u64_e(out, v, little);
            }
            PrimKind::F32 => {
                let v = match val {
                    TValue::F32(x) => *x,
                    TValue::F64(x) => *x as f32,
                    TValue::I32(x) => *x as f32,
                    _ => bail!("expected f32 for {}", node.name),
                };
                if little {
                    out.extend_from_slice(&v.to_le_bytes());
                } else {
                    out.extend_from_slice(&v.to_be_bytes());
                }
            }
            PrimKind::F64 => {
                let v = match val {
                    TValue::F64(x) => *x,
                    TValue::F32(x) => *x as f64,
                    TValue::I32(x) => *x as f64,
                    _ => bail!("expected f64 for {}", node.name),
                };
                if little {
                    out.extend_from_slice(&v.to_le_bytes());
                } else {
                    out.extend_from_slice(&v.to_be_bytes());
                }
            }
        },
        TNodeKind::String => {
            let s = val
                .as_str()
                .with_context(|| format!("expected string for {}", node.name))?;
            let b = s.as_bytes();
            wr_i32_e(out, i32::try_from(b.len())?, little);
            out.extend_from_slice(b);
        }
        TNodeKind::TypelessData => {
            let b = val
                .as_bytes()
                .with_context(|| format!("expected bytes for {}", node.name))?;
            wr_i32_e(out, i32::try_from(b.len())?, little);
            out.extend_from_slice(b);
        }
        TNodeKind::Array { elem, elem_prim } => match (elem_prim, val) {
            (Some(pk), TValue::Bytes(b)) if pk.width() == 1 => {
                wr_i32_e(out, i32::try_from(b.len())?, little);
                out.extend_from_slice(b);
            }
            (_, TValue::Bytes(b)) if matches!(&elem.kind, TNodeKind::Prim(pk) if pk.width() == 1) => {
                wr_i32_e(out, i32::try_from(b.len())?, little);
                out.extend_from_slice(b);
            }
            (_, TValue::Array(items)) => {
                if items.len() > MAX_LIST {
                    bail!("array {} exceeded max length", node.name);
                }
                wr_i32_e(out, i32::try_from(items.len())?, little);
                for x in items {
                    write_value(elem, x, out, little)?;
                }
            }
            _ => bail!("expected array/bytes for {}", node.name),
        },
        TNodeKind::Struct => {
            let fields = val
                .as_struct()
                .with_context(|| format!("expected struct for {}", node.name))?;
            for c in &node.children {
                let fv = fields
                    .iter()
                    .find(|(k, _)| k == &c.name)
                    .map(|(_, v)| v)
                    .with_context(|| format!("struct {} missing field {}", node.name, c.name))?;
                write_value(c, fv, out, little)?;
            }
        }
    }
    if node.align {
        while (out.len() & 3) != 0 {
            out.push(0);
        }
    }
    if out.len() > MAX_OBJECT {
        bail!("serialized object exceeded maximum size");
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SType {
    pub class_id: i32,
    pub script_index: i16,
    pub script_id: Option<[u8; 16]>,
    pub root: Option<TNode>,
    pub raw: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SObj {
    pub path_id: i64,
    pub start: i64,
    pub size: u32,
    pub type_index: usize,
    pub data: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct SExternal {
    pub temp_empty: String,
    pub guid: [u8; 16],
    pub ext_type: i32,
    pub path: String,
}

fn parse_type(b: &[u8], p: &mut usize, little: bool) -> Result<SType> {
    let start = *p;
    let class_id = rd_i32_e(b, p, little)?;
    *p += 1; // is_stripped
    let script_index = rd_i16_e(b, p, little)?;
    let script_id = if class_id == 114 {
        let mut id = [0u8; 16];
        id.copy_from_slice(b.get(*p..*p + 16).context("script_id EOF")?);
        *p += 16;
        Some(id)
    } else {
        None
    };
    *p += 16; // old_type_hash

    let nc = rd_i32_e(b, p, little)?;
    let ss = rd_i32_e(b, p, little)?;
    if !(0..=(1 << 20)).contains(&nc) || !(0..=(1 << 24)).contains(&ss) {
        bail!("damaged type tree node/string counts ({nc}, {ss})");
    }
    let nodes_at = *p;
    *p += (nc as usize) * 32;
    let strs = b.get(*p..*p + ss as usize).context("type tree strings EOF")?;
    *p += ss as usize;

    let mut flat: Vec<TNode> = Vec::with_capacity(nc as usize);
    for i in 0..(nc as usize) {
        let mut q = nodes_at + i * 32;
        let _ver = rd_u16_e(b, &mut q, little)?;
        let lvl = *b.get(q).context("node lvl EOF")?;
        q += 1;
        let _tf = *b.get(q).context("node tf EOF")?;
        q += 1;
        let ts = rd_u32_e(b, &mut q, little)?;
        let ns = rd_u32_e(b, &mut q, little)?;
        let bs = rd_i32_e(b, &mut q, little)?;
        let _ix = rd_i32_e(b, &mut q, little)?;
        let mf = rd_i32_e(b, &mut q, little)?;
        let _h = rd_u64_e(b, &mut q, little)?;
        flat.push(TNode {
            type_name: tstr(strs, ts),
            name: tstr(strs, ns),
            level: lvl,
            size: bs,
            flags: mf,
            align: false,
            min_size: 0,
            kind: TNodeKind::Struct,
            children: Vec::new(),
        });
    }

    // Reconstruct tree hierarchy from level numbers.
    let mut root: Option<TNode> = None;
    if !flat.is_empty() {
        let mut stack: Vec<TNode> = Vec::new();
        for n in flat {
            while let Some(top) = stack.last() {
                if top.level >= n.level {
                    let done = stack.pop().unwrap();
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(done);
                    } else {
                        root = Some(done);
                    }
                } else {
                    break;
                }
            }
            stack.push(n);
        }
        while let Some(done) = stack.pop() {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(done);
            } else {
                root = Some(done);
            }
        }
    }
    if let Some(ref mut r) = root {
        r.prepare()?;
    }

    let deps = rd_i32_e(b, p, little)?;
    if !(0..=(1 << 16)).contains(&deps) {
        bail!("damaged type tree deps count: {deps}");
    }
    *p += (deps as usize) * 4;
    let raw = b[start..*p].to_vec();
    Ok(SType {
        class_id,
        script_index,
        script_id,
        root,
        raw,
    })
}

/// Unity SerializedFile v22 with full TypeTree read/write support (exact port of `recomp/h3mod.py`).
#[derive(Debug, Clone)]
pub struct TypeTreeSFile {
    raw: Vec<u8>,
    pub version: u32,
    pub little: bool,
    pub data_offset: usize,
    meta_start: usize,
    meta_head: Vec<u8>,
    platform_off: usize,
    pub target_platform: i32,
    pub unity_version: String,
    pub types: Vec<SType>,
    pub objects: BTreeMap<i64, SObj>,
    pub order: Vec<i64>,
    pub scripts: Vec<(i32, i64)>,
    pub externals: Vec<SExternal>,
    meta_tail: Vec<u8>,
}

impl TypeTreeSFile {
    pub fn parse(b: Vec<u8>) -> Result<Self> {
        if b.len() < 48 {
            bail!("serialized file too short ({} bytes)", b.len());
        }
        let version = u32::from_be_bytes([b[8], b[9], b[10], b[11]]);
        if version != 22 {
            bail!("serialized file version {version} is not supported (expected 22)");
        }
        let little = b[16] == 0;
        let meta_size = u32::from_be_bytes([b[20], b[21], b[22], b[23]]) as usize;
        let _fs = i64::from_be_bytes([b[24], b[25], b[26], b[27], b[28], b[29], b[30], b[31]]);
        let data_offset =
            i64::from_be_bytes([b[32], b[33], b[34], b[35], b[36], b[37], b[38], b[39]]) as usize;

        let meta_start = 48usize;
        let mut p = meta_start;
        let unity_version = rd_cstr_limit(&b, &mut p, 64)?;
        let platform_off = p - meta_start;
        let target_platform = rd_i32_e(&b, &mut p, little)?;
        let has_tree = *b.get(p).context("has_type_tree EOF")?;
        if has_tree == 0 {
            bail!("serialized file has no type trees");
        }
        p += 1;
        let meta_head = b[meta_start..p].to_vec();

        let nt = rd_i32_e(&b, &mut p, little)? as usize;
        let mut types = Vec::with_capacity(nt);
        for _ in 0..nt {
            types.push(parse_type(&b, &mut p, little)?);
        }

        let no = rd_i32_e(&b, &mut p, little)? as usize;
        let mut objects = BTreeMap::new();
        let mut order = Vec::with_capacity(no);
        for _ in 0..no {
            p = (p + 3) & !3;
            let pid = rd_i64_e(&b, &mut p, little)?;
            let start = rd_i64_e(&b, &mut p, little)?;
            let size = rd_u32_e(&b, &mut p, little)?;
            let ti = rd_i32_e(&b, &mut p, little)? as usize;
            if ti >= types.len() {
                bail!("bad type index {ti} for object {pid}");
            }
            objects.insert(
                pid,
                SObj {
                    path_id: pid,
                    start,
                    size,
                    type_index: ti,
                    data: None,
                },
            );
            order.push(pid);
        }

        let ns = rd_i32_e(&b, &mut p, little)? as usize;
        let mut scripts = Vec::with_capacity(ns);
        for _ in 0..ns {
            let fi = rd_i32_e(&b, &mut p, little)?;
            p = (p + 3) & !3;
            let lid = rd_i64_e(&b, &mut p, little)?;
            scripts.push((fi, lid));
        }

        let ne = rd_i32_e(&b, &mut p, little)? as usize;
        let mut externals = Vec::with_capacity(ne);
        for _ in 0..ne {
            let temp_empty = rd_cstr_limit(&b, &mut p, 1024)?;
            let mut guid = [0u8; 16];
            guid.copy_from_slice(b.get(p..p + 16).context("ext guid EOF")?);
            p += 16;
            let ext_type = rd_i32_e(&b, &mut p, little)?;
            let path = rd_cstr_limit(&b, &mut p, 1024)?;
            externals.push(SExternal {
                temp_empty,
                guid,
                ext_type,
                path,
            });
        }

        let meta_end = (meta_start + meta_size).min(b.len());
        let meta_tail = if p <= meta_end {
            b[p..meta_end].to_vec()
        } else {
            Vec::new()
        };

        Ok(Self {
            raw: b,
            version,
            little,
            data_offset,
            meta_start,
            meta_head,
            platform_off,
            target_platform,
            unity_version,
            types,
            objects,
            order,
            scripts,
            externals,
            meta_tail,
        })
    }

    pub fn set_target_platform(&mut self, platform: i32) {
        self.target_platform = platform;
        let bytes = if self.little {
            platform.to_le_bytes()
        } else {
            platform.to_be_bytes()
        };
        self.meta_head[self.platform_off..self.platform_off + 4].copy_from_slice(&bytes);
    }

    pub fn class_id(&self, path_id: i64) -> Option<i32> {
        let obj = self.objects.get(&path_id)?;
        Some(self.types[obj.type_index].class_id)
    }

    pub fn raw_data(&self, path_id: i64) -> Option<&[u8]> {
        let obj = self.objects.get(&path_id)?;
        if let Some(ref d) = obj.data {
            return Some(d.as_slice());
        }
        let a = self.data_offset.checked_add(obj.start as usize)?;
        let end = a.checked_add(obj.size as usize)?;
        self.raw.get(a..end)
    }

    pub fn set_data(&mut self, path_id: i64, data: Vec<u8>) -> Result<()> {
        let obj = self
            .objects
            .get_mut(&path_id)
            .with_context(|| format!("object {path_id} not found"))?;
        obj.size = u32::try_from(data.len())?;
        obj.data = Some(data);
        Ok(())
    }

    pub fn read_tree(&self, path_id: i64, whole: bool) -> Result<TValue> {
        let obj = self
            .objects
            .get(&path_id)
            .with_context(|| format!("object {path_id} not found"))?;
        let root = self.types[obj.type_index]
            .root
            .as_ref()
            .with_context(|| format!("object {path_id} has no type tree"))?;
        let d = self
            .raw_data(path_id)
            .with_context(|| format!("object {path_id} data out of bounds"))?;
        let mut p = 0usize;
        let val = read_value(root, d, &mut p, self.little)?;
        if whole && p != d.len() {
            bail!(
                "object {path_id}: type tree consumed {p} of {} bytes (managed references present)",
                d.len()
            );
        }
        Ok(val)
    }

    pub fn write_tree(&mut self, path_id: i64, val: &TValue) -> Result<()> {
        let obj = self
            .objects
            .get(&path_id)
            .with_context(|| format!("object {path_id} not found"))?;
        let root = self.types[obj.type_index]
            .root
            .as_ref()
            .with_context(|| format!("object {path_id} has no type tree"))?;
        let mut out = Vec::new();
        write_value(root, val, &mut out, self.little)?;
        self.set_data(path_id, out)
    }

    /// Resolve a Unity PPtr `(m_FileID, m_PathID)` using this file's `externals` table.
    pub fn resolve_pptr(&self, self_name: &str, file_id: i32, path_id: i64) -> Option<(String, i64)> {
        if path_id == 0 {
            return None;
        }
        if file_id == 0 {
            return Some((self_name.to_string(), path_id));
        }
        let ext = self.externals.get((file_id - 1) as usize)?;
        let base = ext
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&ext.path)
            .to_string();
        Some((base, path_id))
    }

    /// Serialize back to Unity SerializedFile v22, compacting objects cleanly (8-byte aligned)
    /// so repeated edits never leave dead duplicate payloads behind.
    pub fn write(&self) -> Result<Vec<u8>> {
        let little = self.little;
        let est: usize = self
            .order
            .iter()
            .map(|pid| {
                let o = &self.objects[pid];
                o.data.as_ref().map_or(o.size as usize, Vec::len) + 8
            })
            .sum();
        let mut blob: Vec<u8> = Vec::with_capacity(est);
        let mut starts: BTreeMap<i64, i64> = BTreeMap::new();
        for pid in &self.order {
            let o = &self.objects[pid];
            while blob.len() % 8 != 0 {
                blob.push(0);
            }
            starts.insert(*pid, blob.len() as i64);
            if let Some(ref d) = o.data {
                blob.extend_from_slice(d);
            } else {
                let s = self
                    .data_offset
                    .checked_add(o.start as usize)
                    .context("object start overflow")?;
                let e = s
                    .checked_add(o.size as usize)
                    .context("object end overflow")?;
                let slice = self
                    .raw
                    .get(s..e)
                    .with_context(|| format!("object {pid} out of bounds"))?;
                blob.extend_from_slice(slice);
            }
        }

        let hl = self.meta_start;
        let mut meta = self.meta_head.clone();
        let align4 = |m: &mut Vec<u8>| {
            while (hl + m.len()) % 4 != 0 {
                m.push(0);
            }
        };

        wr_i32_e(&mut meta, i32::try_from(self.types.len())?, little);
        for t in &self.types {
            meta.extend_from_slice(&t.raw);
        }

        wr_i32_e(&mut meta, i32::try_from(self.objects.len())?, little);
        for (&pid, o) in &self.objects {
            // BTreeMap iterates sorted by path_id (Unity binary search requirement).
            align4(&mut meta);
            wr_i64_e(&mut meta, pid, little);
            wr_i64_e(&mut meta, starts.get(&pid).copied().unwrap_or(o.start), little);
            wr_u32_e(&mut meta, o.size, little);
            wr_i32_e(&mut meta, i32::try_from(o.type_index)?, little);
        }

        wr_i32_e(&mut meta, i32::try_from(self.scripts.len())?, little);
        for &(fi, lid) in &self.scripts {
            wr_i32_e(&mut meta, fi, little);
            align4(&mut meta);
            wr_i64_e(&mut meta, lid, little);
        }

        wr_i32_e(&mut meta, i32::try_from(self.externals.len())?, little);
        for e in &self.externals {
            meta.extend_from_slice(e.temp_empty.as_bytes());
            meta.push(0);
            meta.extend_from_slice(&e.guid);
            wr_i32_e(&mut meta, e.ext_type, little);
            meta.extend_from_slice(e.path.as_bytes());
            meta.push(0);
        }
        meta.extend_from_slice(&self.meta_tail);

        let data_offset = self.data_offset.max((hl + meta.len() + 15) & !15);
        let size = data_offset + blob.len();

        let mut out = Vec::with_capacity(size);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&self.version.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());
        out.push(if little { 0 } else { 1 });
        out.extend_from_slice(&[0u8; 3]);
        out.extend_from_slice(&(meta.len() as u32).to_be_bytes());
        out.extend_from_slice(&(size as i64).to_be_bytes());
        out.extend_from_slice(&(data_offset as i64).to_be_bytes());
        out.extend_from_slice(&0i64.to_be_bytes());
        out.extend_from_slice(&meta);
        out.resize(data_offset, 0);
        out.extend_from_slice(&blob);
        Ok(out)
    }
}
