//! Safe Rust representation of libmpv values (`mpv_node`) and events (`mpv_event`).

use std::ffi::{CStr, CString, c_char};
use std::ptr;

use super::ffi::{
    MPV_FORMAT_BYTE_ARRAY, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MPV_FORMAT_INT64, MPV_FORMAT_NODE,
    MPV_FORMAT_NODE_ARRAY, MPV_FORMAT_NODE_MAP, MPV_FORMAT_NONE, MPV_FORMAT_STRING, MpvNode,
    MpvNodeList, MpvNodeUnion, to_cstring,
};

#[derive(Debug, Clone, PartialEq)]
pub enum MpvValue {
    None,
    String(String),
    Flag(bool),
    Int64(i64),
    Double(f64),
    Array(Vec<MpvValue>),
    Map(Vec<(String, MpvValue)>),
}

impl MpvValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Flag(b) => Some(*b),
            Self::String(s) => match s.as_str() {
                "yes" | "true" => Some(true),
                "no" | "false" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int64(v) => Some(*v),
            Self::Double(d) if d.is_finite() => Some(d.round() as i64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Double(d) if d.is_finite() => Some(*d),
            Self::Int64(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[MpvValue]> {
        match self {
            Self::Array(arr) => Some(arr.as_slice()),
            _ => None,
        }
    }

    pub fn map_get(&self, key: &str) -> Option<&MpvValue> {
        match self {
            Self::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn map_str(&self, key: &str) -> Option<&str> {
        self.map_get(key).and_then(MpvValue::as_str)
    }

    pub fn map_bool(&self, key: &str) -> Option<bool> {
        self.map_get(key).and_then(MpvValue::as_bool)
    }

    pub fn map_i64(&self, key: &str) -> Option<i64> {
        self.map_get(key).and_then(MpvValue::as_i64)
    }

    pub fn map_f64(&self, key: &str) -> Option<f64> {
        self.map_get(key).and_then(MpvValue::as_f64)
    }

    /// Converts a raw `mpv_event_property` `(format, data)` pointer pair into an owned `MpvValue`.
    ///
    /// # Safety
    /// `data` must point to valid memory matching `format` for the duration of the call, or be null.
    pub unsafe fn from_property_data(format: i32, data: *mut std::ffi::c_void) -> Self {
        if data.is_null() {
            return Self::None;
        }
        // SAFETY: caller guarantees `data` matches `format`.
        unsafe {
            match format {
                MPV_FORMAT_NONE => Self::None,
                MPV_FORMAT_STRING => {
                    let s_ptr = *(data as *const *const c_char);
                    if s_ptr.is_null() {
                        Self::None
                    } else {
                        Self::String(CStr::from_ptr(s_ptr).to_string_lossy().into_owned())
                    }
                }
                MPV_FORMAT_FLAG => Self::Flag(*(data as *const i32) != 0),
                MPV_FORMAT_INT64 => Self::Int64(*(data as *const i64)),
                MPV_FORMAT_DOUBLE => Self::Double(*(data as *const f64)),
                MPV_FORMAT_NODE => Self::from_node(&*(data as *const MpvNode)),
                _ => Self::None,
            }
        }
    }

    /// Converts a borrowed `MpvNode` into an owned `MpvValue`.
    ///
    /// # Safety
    /// `node` and all transitively referenced pointers must be valid for reads.
    pub unsafe fn from_node(node: &MpvNode) -> Self {
        // SAFETY: we inspect only the union field matching `node.format`.
        unsafe {
            match node.format {
                MPV_FORMAT_NONE | MPV_FORMAT_BYTE_ARRAY => Self::None,
                MPV_FORMAT_STRING => {
                    let s_ptr = node.u.string;
                    if s_ptr.is_null() {
                        Self::None
                    } else {
                        Self::String(CStr::from_ptr(s_ptr).to_string_lossy().into_owned())
                    }
                }
                MPV_FORMAT_FLAG => Self::Flag(node.u.flag != 0),
                MPV_FORMAT_INT64 => Self::Int64(node.u.int64),
                MPV_FORMAT_DOUBLE => Self::Double(node.u.double_),
                MPV_FORMAT_NODE_ARRAY => {
                    let list = node.u.list;
                    if list.is_null() || (*list).num <= 0 || (*list).values.is_null() {
                        return Self::Array(Vec::new());
                    }
                    let count = (*list).num as usize;
                    let mut out = Vec::with_capacity(count);
                    for i in 0..count {
                        out.push(Self::from_node(&*(*list).values.add(i)));
                    }
                    Self::Array(out)
                }
                MPV_FORMAT_NODE_MAP => {
                    let list = node.u.list;
                    if list.is_null()
                        || (*list).num <= 0
                        || (*list).values.is_null()
                        || (*list).keys.is_null()
                    {
                        return Self::Map(Vec::new());
                    }
                    let count = (*list).num as usize;
                    let mut out = Vec::with_capacity(count);
                    for i in 0..count {
                        let k_ptr = *(*list).keys.add(i);
                        let key = if k_ptr.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(k_ptr).to_string_lossy().into_owned()
                        };
                        let val = Self::from_node(&*(*list).values.add(i));
                        out.push((key, val));
                    }
                    Self::Map(out)
                }
                _ => Self::None,
            }
        }
    }
}

/// Arena owning backing storage for a temporary `MpvNode` tree passed to `mpv_command_node_async`.
#[derive(Default)]
pub struct NodeArena {
    strings: Vec<CString>,
    node_vecs: Vec<Vec<MpvNode>>,
    key_vecs: Vec<Vec<*mut c_char>>,
    // Boxed for pointer stability: MpvNode values hold raw pointers to MpvNodeList.
    #[allow(clippy::vec_box)]
    lists: Vec<Box<MpvNodeList>>,
}

impl NodeArena {
    pub fn build(&mut self, value: &MpvValue) -> MpvNode {
        match value {
            MpvValue::None => MpvNode::default(),
            MpvValue::String(s) => {
                let cs = to_cstring(s);
                let ptr = cs.as_ptr() as *mut c_char;
                self.strings.push(cs);
                MpvNode {
                    u: MpvNodeUnion { string: ptr },
                    format: MPV_FORMAT_STRING,
                }
            }
            MpvValue::Flag(b) => MpvNode {
                u: MpvNodeUnion {
                    flag: i32::from(*b),
                },
                format: MPV_FORMAT_FLAG,
            },
            MpvValue::Int64(v) => MpvNode {
                u: MpvNodeUnion { int64: *v },
                format: MPV_FORMAT_INT64,
            },
            MpvValue::Double(d) => MpvNode {
                u: MpvNodeUnion { double_: *d },
                format: MPV_FORMAT_DOUBLE,
            },
            MpvValue::Array(items) => {
                let mut nodes: Vec<MpvNode> = items.iter().map(|v| self.build(v)).collect();
                let num = nodes.len() as i32;
                let values_ptr = if nodes.is_empty() {
                    ptr::null_mut()
                } else {
                    nodes.as_mut_ptr()
                };
                self.node_vecs.push(nodes);
                let mut list = Box::new(MpvNodeList {
                    num,
                    values: values_ptr,
                    keys: ptr::null_mut(),
                });
                let list_ptr = &mut *list as *mut MpvNodeList;
                self.lists.push(list);
                MpvNode {
                    u: MpvNodeUnion { list: list_ptr },
                    format: MPV_FORMAT_NODE_ARRAY,
                }
            }
            MpvValue::Map(entries) => {
                let mut nodes: Vec<MpvNode> = Vec::with_capacity(entries.len());
                let mut keys: Vec<*mut c_char> = Vec::with_capacity(entries.len());
                for (k, v) in entries {
                    let cs = to_cstring(k);
                    keys.push(cs.as_ptr() as *mut c_char);
                    self.strings.push(cs);
                    nodes.push(self.build(v));
                }
                let num = nodes.len() as i32;
                let values_ptr = if nodes.is_empty() {
                    ptr::null_mut()
                } else {
                    nodes.as_mut_ptr()
                };
                let keys_ptr = if keys.is_empty() {
                    ptr::null_mut()
                } else {
                    keys.as_mut_ptr()
                };
                self.node_vecs.push(nodes);
                self.key_vecs.push(keys);
                let mut list = Box::new(MpvNodeList {
                    num,
                    values: values_ptr,
                    keys: keys_ptr,
                });
                let list_ptr = &mut *list as *mut MpvNodeList;
                self.lists.push(list);
                MpvNode {
                    u: MpvNodeUnion { list: list_ptr },
                    format: MPV_FORMAT_NODE_MAP,
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum MpvEvent {
    PropertyChange {
        name: String,
        value: MpvValue,
    },
    FileLoaded,
    StartFile,
    PlaybackRestart,
    VideoReconfig,
    EndFile {
        reason: i32,
        error: i32,
    },
    CommandReply {
        reply_id: u64,
        error: i32,
    },
    GetPropertyReply {
        reply_id: u64,
        error: i32,
        value: MpvValue,
    },
    LogMessage {
        level: String,
        prefix: String,
        text: String,
    },
    Shutdown,
}
