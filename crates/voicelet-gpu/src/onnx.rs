//! Minimal streaming reader for the ONNX protobuf subset used by the Qwen3-ASR
//! model package (ModelProto/GraphProto/NodeProto/TensorProto). Big raw
//! initializer payloads stay on disk and are referenced by file offset so the
//! engine never duplicates the model in RAM.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

pub const DT_FLOAT: u32 = 1;
pub const DT_UINT8: u32 = 2;
pub const DT_INT8: u32 = 3;
pub const DT_INT32: u32 = 6;
pub const DT_INT64: u32 = 7;
pub const DT_BOOL: u32 = 9;

#[derive(Debug, Clone)]
pub enum TensorData {
    RawFile { offset: u64, len: u64 },
    OwnedRaw(Vec<u8>),
    F32(Vec<f32>),
    I32(Vec<i32>),
    Missing,
}

#[derive(Debug, Clone)]
pub struct TensorRef {
    pub dims: Vec<u64>,
    pub dtype: u32,
    pub data: TensorData,
}

#[derive(Debug, Clone)]
pub struct NodeRef {
    pub op_type: String,
    pub name: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub const_tensor: Option<TensorRef>,
}

pub struct OnnxFile {
    pub path: PathBuf,
    pub tensors: HashMap<String, TensorRef>,
    pub nodes: Vec<NodeRef>,
}

impl OnnxFile {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
        let mut r = StreamingReader::new(file)?;
        let mut tensors = HashMap::new();
        let mut nodes = Vec::new();
        r.parse_model(&mut tensors, &mut nodes)
            .with_context(|| format!("parse ONNX {}", path.display()))?;
        for node in &nodes {
            if let Some(t) = &node.const_tensor {
                if let Some(out) = node.outputs.first() {
                    tensors.insert(out.clone(), t.clone());
                }
            }
        }
        Ok(Self {
            path: path.to_path_buf(),
            tensors,
            nodes,
        })
    }

    pub fn open_file(&self) -> Result<File> {
        File::open(&self.path).with_context(|| format!("open {}", self.path.display()))
    }

    pub fn tensor(&self, name: &str) -> Result<&TensorRef> {
        self.tensors
            .get(name)
            .ok_or_else(|| anyhow!("ONNX tensor not found: {name}"))
    }

    pub fn read_raw(&self, name: &str, file: &mut File) -> Result<Vec<u8>> {
        let t = self.tensor(name)?;
        read_raw_tensor(t, file)
    }

    pub fn read_f32(&self, name: &str, file: &mut File) -> Result<Vec<f32>> {
        let t = self.tensor(name)?;
        read_f32_tensor(t, file)
    }

    pub fn read_i32(&self, name: &str, file: &mut File) -> Result<Vec<i32>> {
        let t = self.tensor(name)?;
        read_i32_tensor(t, file)
    }

    pub fn read_owned_bytes(&self, name: &str) -> Result<&[u8]> {
        let t = self.tensor(name)?;
        match &t.data {
            TensorData::OwnedRaw(v) => Ok(v.as_slice()),
            _ => bail!("tensor {name} has no owned raw bytes"),
        }
    }
}

pub fn read_raw_tensor(t: &TensorRef, file: &mut File) -> Result<Vec<u8>> {
    match &t.data {
        TensorData::RawFile { offset, len } => {
            file.seek(SeekFrom::Start(*offset))?;
            let mut buf = vec![0u8; *len as usize];
            file.read_exact(&mut buf)?;
            Ok(buf)
        }
        TensorData::OwnedRaw(v) => Ok(v.clone()),
        TensorData::F32(v) => Ok(bytemuck::cast_slice(v).to_vec()),
        TensorData::I32(v) => Ok(bytemuck::cast_slice(v).to_vec()),
        TensorData::Missing => bail!("tensor has no data"),
    }
}

pub fn read_f32_tensor(t: &TensorRef, file: &mut File) -> Result<Vec<f32>> {
    match &t.data {
        TensorData::F32(v) => Ok(v.clone()),
        TensorData::RawFile { .. } | TensorData::OwnedRaw(_) => {
            let raw = read_raw_tensor(t, file)?;
            if raw.len() % 4 != 0 {
                bail!("f32 tensor raw length {} not divisible by 4", raw.len());
            }
            Ok(raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect())
        }
        TensorData::I32(_) => bail!("expected f32 tensor, got i32"),
        TensorData::Missing => bail!("tensor has no data"),
    }
}

pub fn read_i32_tensor(t: &TensorRef, file: &mut File) -> Result<Vec<i32>> {
    match &t.data {
        TensorData::I32(v) => Ok(v.clone()),
        TensorData::RawFile { .. } | TensorData::OwnedRaw(_) => {
            let raw = read_raw_tensor(t, file)?;
            Ok(raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect())
        }
        _ => bail!("expected i32 tensor"),
    }
}

struct StreamingReader {
    r: BufReader<File>,
    pos: u64,
    len: u64,
    last_tensor_name: Option<String>,
}

impl StreamingReader {
    fn new(file: File) -> Result<Self> {
        let len = file.metadata()?.len();
        Ok(Self {
            r: BufReader::new(file),
            pos: 0,
            len,
            last_tensor_name: None,
        })
    }

    fn read_u8(&mut self) -> Result<u8> {
        let mut b = [0u8; 1];
        self.r.read_exact(&mut b)?;
        self.pos += 1;
        Ok(b[0])
    }

    fn read_varint(&mut self) -> Result<u64> {
        let mut out = 0u64;
        let mut shift = 0u32;
        loop {
            let b = self.read_u8()?;
            out |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(out);
            }
            shift += 7;
            if shift >= 70 {
                bail!("invalid varint");
            }
        }
    }

    fn skip(&mut self, n: u64) -> Result<()> {
        if self.pos + n > self.len {
            bail!("skip past end of file");
        }
        self.r.seek(SeekFrom::Current(n as i64))?;
        self.pos += n;
        Ok(())
    }

    fn read_exact_vec(&mut self, n: u64) -> Result<Vec<u8>> {
        if self.pos + n > self.len {
            bail!("read past end of file");
        }
        let mut v = vec![0u8; n as usize];
        self.r.read_exact(&mut v)?;
        self.pos += n;
        Ok(v)
    }

    fn skip_field(&mut self, wire: u8) -> Result<()> {
        match wire {
            0 => {
                self.read_varint()?;
            }
            1 => self.skip(8)?,
            2 => {
                let n = self.read_varint()?;
                self.skip(n)?;
            }
            5 => self.skip(4)?,
            other => bail!("unsupported protobuf wire type {other}"),
        }
        Ok(())
    }

    fn parse_model(
        &mut self,
        tensors: &mut HashMap<String, TensorRef>,
        nodes: &mut Vec<NodeRef>,
    ) -> Result<()> {
        let mut found_graph = false;
        while self.pos < self.len {
            let key = self.read_varint()?;
            let field = (key >> 3) as u32;
            let wire = (key & 7) as u8;
            if field == 7 && wire == 2 {
                let n = self.read_varint()?;
                self.parse_graph(n, tensors, nodes)?;
                found_graph = true;
            } else {
                self.skip_field(wire)?;
            }
        }
        if !found_graph {
            bail!("ONNX model has no graph");
        }
        Ok(())
    }

    fn parse_graph(
        &mut self,
        n: u64,
        tensors: &mut HashMap<String, TensorRef>,
        nodes: &mut Vec<NodeRef>,
    ) -> Result<()> {
        let end = self.pos + n;
        while self.pos < end {
            let key = self.read_varint()?;
            let field = (key >> 3) as u32;
            let wire = (key & 7) as u8;
            match (field, wire) {
                (1, 2) => {
                    let len = self.read_varint()?;
                    let bytes = self.read_exact_vec(len)?;
                    if let Some(node) = parse_node(&bytes)? {
                        nodes.push(node);
                    }
                }
                (5, 2) => {
                    let len = self.read_varint()?;
                    let tref = self.parse_tensor_stream(len)?;
                    // Name was read inside parse_tensor_stream; stash via side channel.
                    let name = self.last_tensor_name.take().unwrap_or_default();
                    if !name.is_empty() {
                        tensors.insert(name, tref);
                    }
                }
                _ => self.skip_field(wire)?,
            }
        }
        Ok(())
    }

    fn parse_tensor_stream(&mut self, n: u64) -> Result<TensorRef> {
        let end = self.pos + n;
        let mut dims = Vec::new();
        let mut dtype = 0u32;
        let mut name = String::new();
        let mut raw: Option<(u64, u64)> = None;
        let mut f32v: Vec<f32> = Vec::new();
        let mut i32v: Vec<i32> = Vec::new();
        while self.pos < end {
            let key = self.read_varint()?;
            let field = (key >> 3) as u32;
            let wire = (key & 7) as u8;
            match (field, wire) {
                (1, 2) => {
                    let len = self.read_varint()?;
                    let bytes = self.read_exact_vec(len)?;
                    let mut i = 0;
                    while i < bytes.len() {
                        let (v, used) = decode_varint(&bytes[i..])?;
                        dims.push(v);
                        i += used;
                    }
                }
                (1, 0) => dims.push(self.read_varint()?),
                (2, 0) => dtype = self.read_varint()? as u32,
                (4, 2) => {
                    let len = self.read_varint()?;
                    let bytes = self.read_exact_vec(len)?;
                    for c in bytes.as_chunks::<4>().0 {
                        f32v.push(f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                    }
                }
                (4, 5) => {
                    let b = self.read_exact_vec(4)?;
                    f32v.push(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                }
                (5, 2) => {
                    let len = self.read_varint()?;
                    let bytes = self.read_exact_vec(len)?;
                    let mut i = 0;
                    while i < bytes.len() {
                        let (v, used) = decode_varint(&bytes[i..])?;
                        i32v.push(v as i32);
                        i += used;
                    }
                }
                (5, 0) => i32v.push(self.read_varint()? as i32),
                (8, 2) => {
                    let len = self.read_varint()?;
                    let bytes = self.read_exact_vec(len)?;
                    name = String::from_utf8_lossy(&bytes).into_owned();
                }
                (9, 2) => {
                    let len = self.read_varint()?;
                    let offset = self.pos;
                    self.skip(len)?;
                    raw = Some((offset, len));
                }
                (13, 2) | (14, 0) | (3, 0) | (3, 2) => {
                    // external_data / data_location / segment: unused in single-file models
                    self.skip_field(wire)?;
                }
                _ => self.skip_field(wire)?,
            }
        }
        let data = if let Some((offset, len)) = raw {
            TensorData::RawFile { offset, len }
        } else if !f32v.is_empty() {
            TensorData::F32(f32v)
        } else if !i32v.is_empty() {
            TensorData::I32(i32v)
        } else {
            TensorData::Missing
        };
        self.last_tensor_name = Some(name);
        Ok(TensorRef { dims, dtype, data })
    }
}

// extra field kept out of struct literal above
impl StreamingReader {
    #[allow(dead_code)]
    fn _unused(&self) {}
}

fn decode_varint(bytes: &[u8]) -> Result<(u64, usize)> {
    let mut out = 0u64;
    let mut shift = 0u32;
    for (i, &b) in bytes.iter().enumerate() {
        out |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok((out, i + 1));
        }
        shift += 7;
        if shift >= 70 {
            bail!("invalid varint");
        }
    }
    bail!("truncated varint")
}

fn parse_node(bytes: &[u8]) -> Result<Option<NodeRef>> {
    let mut op_type = String::new();
    let mut name = String::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut const_tensor = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let (key, used) = decode_varint(&bytes[i..])?;
        i += used;
        let field = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        match (field, wire) {
            (1, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                inputs.push(String::from_utf8_lossy(&bytes[i..end]).into_owned());
                i = end;
            }
            (2, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                outputs.push(String::from_utf8_lossy(&bytes[i..end]).into_owned());
                i = end;
            }
            (3, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                name = String::from_utf8_lossy(&bytes[i..end]).into_owned();
                i = end;
            }
            (4, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                op_type = String::from_utf8_lossy(&bytes[i..end]).into_owned();
                i = end;
            }
            (5, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                if let Some((_, t)) = parse_attribute_bytes(&bytes[i..end])? {
                    const_tensor = Some(t);
                }
                i = end;
            }
            _ => {
                let (consumed, _) = skip_proto_field(bytes, i, wire)?;
                i = consumed;
            }
        }
    }
    if op_type.is_empty() {
        return Ok(None);
    }
    Ok(Some(NodeRef {
        op_type,
        name,
        inputs,
        outputs,
        const_tensor,
    }))
}

fn parse_attribute_bytes(bytes: &[u8]) -> Result<Option<(String, TensorRef)>> {
    let mut attr_name = String::new();
    let mut tensor: Option<TensorRef> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let (key, used) = decode_varint(&bytes[i..])?;
        i += used;
        let field = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        if field == 1 && wire == 2 {
            let (len, u) = decode_varint(&bytes[i..])?;
            i += u;
            let end = i + len as usize;
            attr_name = String::from_utf8_lossy(&bytes[i..end]).into_owned();
            i = end;
        } else if field == 5 && wire == 2 {
            let (len, u) = decode_varint(&bytes[i..])?;
            i += u;
            let end = i + len as usize;
            let (_, t) = parse_tensor_slice(&bytes[i..end])?;
            tensor = Some(t);
            i = end;
        } else {
            let (consumed, _) = skip_proto_field(bytes, i, wire)?;
            i = consumed;
        }
    }
    Ok(tensor.map(|t| (attr_name, t)))
}

fn parse_tensor_slice(bytes: &[u8]) -> Result<(String, TensorRef)> {
    let mut dims = Vec::new();
    let mut dtype = 0u32;
    let mut name = String::new();
    let mut raw: Option<Vec<u8>> = None;
    let mut f32v: Vec<f32> = Vec::new();
    let mut i32v: Vec<i32> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let (key, used) = decode_varint(&bytes[i..])?;
        i += used;
        let field = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        match (field, wire) {
            (1, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                let mut j = i;
                while j < end {
                    let (v, used) = decode_varint(&bytes[j..end])?;
                    dims.push(v);
                    j += used;
                }
                i = end;
            }
            (1, 0) => {
                let (v, u) = decode_varint(&bytes[i..])?;
                dims.push(v);
                i += u;
            }
            (2, 0) => {
                let (v, u) = decode_varint(&bytes[i..])?;
                dtype = v as u32;
                i += u;
            }
            (4, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                for c in bytes[i..end].as_chunks::<4>().0 {
                    f32v.push(f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                }
                i = end;
            }
            (4, 5) => {
                f32v.push(f32::from_le_bytes([
                    bytes[i],
                    bytes[i + 1],
                    bytes[i + 2],
                    bytes[i + 3],
                ]));
                i += 4;
            }
            (5, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                let mut j = i;
                while j < end {
                    let (v, used) = decode_varint(&bytes[j..end])?;
                    i32v.push(v as i32);
                    j += used;
                }
                i = end;
            }
            (5, 0) => {
                let (v, u) = decode_varint(&bytes[i..])?;
                i32v.push(v as i32);
                i += u;
            }
            (8, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                name = String::from_utf8_lossy(&bytes[i..end]).into_owned();
                i = end;
            }
            (9, 2) => {
                let (len, u) = decode_varint(&bytes[i..])?;
                i += u;
                let end = i + len as usize;
                raw = Some(bytes[i..end].to_vec());
                i = end;
            }
            _ => {
                let (consumed, _) = skip_proto_field(bytes, i, wire)?;
                i = consumed;
            }
        }
    }
    let data = if let Some(v) = raw {
        TensorData::OwnedRaw(v)
    } else if !f32v.is_empty() {
        TensorData::F32(f32v)
    } else if !i32v.is_empty() {
        TensorData::I32(i32v)
    } else {
        TensorData::Missing
    };
    Ok((name, TensorRef { dims, dtype, data }))
}

fn skip_proto_field(bytes: &[u8], pos: usize, wire: u8) -> Result<(usize, ())> {
    match wire {
        0 => {
            let (_, u) = decode_varint(&bytes[pos..])?;
            Ok((pos + u, ()))
        }
        1 => Ok((pos + 8, ())),
        2 => {
            let (len, u) = decode_varint(&bytes[pos..])?;
            Ok((pos + u + len as usize, ()))
        }
        5 => Ok((pos + 4, ())),
        other => bail!("unsupported protobuf wire type {other}"),
    }
}
