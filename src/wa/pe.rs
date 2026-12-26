//! Minimal PE section parser and byte-pattern scanner with wildcard support.

#[derive(Debug, Clone)]
pub struct PeSection {
    pub name: String,
    pub virtual_address: u32,
    pub virtual_size: u32,
    pub raw_offset: usize,
    pub raw_size: usize,
}

#[derive(Debug, Clone)]
pub struct PeImage<'a> {
    bytes: &'a [u8],
    pub image_base: u32,
    pub timestamp: u32,
    pub image_size: u32,
    pub sections: Vec<PeSection>,
    mapped: bool,
    base_addr: usize,
}

impl<'a> PeImage<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        let (image_base, timestamp, image_size, sections) = parse_pe_headers(bytes)?;
        Ok(Self {
            bytes,
            image_base,
            timestamp,
            image_size,
            sections,
            mapped: false,
            base_addr: image_base as usize,
        })
    }

    /// Parse a live PE32 module directly from memory at `base` (works across Steam,
    /// GOG, CD, cracked, and packed/DRM-wrapped WA 3.8.1 builds without reading disk).
    ///
    /// # Safety
    /// `base` must point to a valid mapped PE32 module that remains loaded for `'a`.
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    pub unsafe fn from_loaded_module(base: usize) -> Result<Self, String> {
        if base == 0 {
            return Err("module base is null".into());
        }
        let hdr = std::slice::from_raw_parts(base as *const u8, 0x1000);
        let (image_base, timestamp, image_size, sections) = parse_pe_headers(hdr)?;
        let bytes = std::slice::from_raw_parts(base as *const u8, image_size as usize);
        Ok(Self {
            bytes,
            image_base,
            timestamp,
            image_size,
            sections,
            mapped: true,
            base_addr: base,
        })
    }

    pub fn is_mapped(&self) -> bool {
        self.mapped
    }

    pub fn base_addr(&self) -> usize {
        self.base_addr
    }

    pub fn section(&self, name: &str) -> Option<&PeSection> {
        self.sections.iter().find(|s| s.name == name)
    }

    pub fn section_bytes(&self, sec: &PeSection) -> Option<&'a [u8]> {
        if self.mapped {
            let start = sec.virtual_address as usize;
            let len = if sec.virtual_size > 0 {
                sec.virtual_size as usize
            } else {
                sec.raw_size
            };
            let end = start.checked_add(len)?.min(self.bytes.len());
            if start > end {
                return None;
            }
            Some(&self.bytes[start..end])
        } else {
            let len = sec.raw_size;
            let end = sec.raw_offset.checked_add(len)?;
            if end > self.bytes.len() {
                return None;
            }
            Some(&self.bytes[sec.raw_offset..end])
        }
    }
}

fn parse_pe_headers(bytes: &[u8]) -> Result<(u32, u32, u32, Vec<PeSection>), String> {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return Err("invalid MZ header".into());
    }
    let pe_off = read_u32(bytes, 0x3C)? as usize;
    if pe_off + 24 + 96 > bytes.len() || &bytes[pe_off..pe_off + 4] != b"PE\0\0" {
        return Err("invalid PE signature".into());
    }
    let num_sections = read_u16(bytes, pe_off + 6)? as usize;
    let timestamp = read_u32(bytes, pe_off + 8)?;
    let opt_size = read_u16(bytes, pe_off + 20)? as usize;
    let opt_off = pe_off + 24;
    let image_base = read_u32(bytes, opt_off + 28)?;
    let image_size = read_u32(bytes, opt_off + 56)?;
    let sec_table = opt_off + opt_size;
    if sec_table + num_sections * 40 > bytes.len() {
        return Err("truncated section table".into());
    }
    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let o = sec_table + i * 40;
        let raw_name = &bytes[o..o + 8];
        let end = raw_name.iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&raw_name[..end]).into_owned();
        let virtual_size = read_u32(bytes, o + 8)?;
        let virtual_address = read_u32(bytes, o + 12)?;
        let raw_size = read_u32(bytes, o + 16)? as usize;
        let raw_offset = read_u32(bytes, o + 20)? as usize;
        sections.push(PeSection {
            name,
            virtual_address,
            virtual_size,
            raw_offset,
            raw_size,
        });
    }
    Ok((image_base, timestamp, image_size, sections))
}

pub fn parse_pattern(spec: &str) -> Result<Vec<Option<u8>>, String> {
    let mut out = Vec::new();
    for tok in spec.split_whitespace() {
        if tok == "??" || tok == "?" {
            out.push(None);
        } else {
            let b = u8::from_str_radix(tok, 16)
                .map_err(|_| format!("invalid hex byte '{tok}' in pattern"))?;
            out.push(Some(b));
        }
    }
    if out.is_empty() {
        return Err("empty pattern".into());
    }
    Ok(out)
}

pub fn find_unique(haystack: &[u8], pattern: &[Option<u8>]) -> Result<usize, String> {
    if pattern.len() > haystack.len() {
        return Err("pattern longer than section".into());
    }
    let mut found: Option<usize> = None;
    let limit = haystack.len() - pattern.len();
    for i in 0..=limit {
        let mut ok = true;
        for (j, &p) in pattern.iter().enumerate() {
            if let Some(byte) = p {
                if haystack[i + j] != byte {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            if found.is_some() {
                return Err("pattern matched more than once".into());
            }
            found = Some(i);
        }
    }
    found.ok_or_else(|| "pattern not found".into())
}

pub fn read_u16(bytes: &[u8], off: usize) -> Result<u16, String> {
    let end = off.checked_add(2).ok_or("offset overflow")?;
    let s = bytes.get(off..end).ok_or("truncated read_u16")?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

pub fn read_u32(bytes: &[u8], off: usize) -> Result<u32, String> {
    let end = off.checked_add(4).ok_or("offset overflow")?;
    let s = bytes.get(off..end).ok_or("truncated read_u32")?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
