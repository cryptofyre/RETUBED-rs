mod p051_global_shared_generic_pointer_calls;
mod p052_global_object_new_ctor_splits;
mod p060_footlong_one_offs_1;
mod p061_global_inlined_math_round;
mod p062_global_ldftn_register_stores;
mod p063_global_finisher_ctor_type;
mod p065_burst_exception_registers;
mod p066_audio_try_get_event;
mod p067_explicit_isystem_oncreate_setup;
mod p070_global_list_view_runtime_offsets;
mod p071_global_ife_enumerator_state_copy;
mod p075_global_null_receiver_self_calls;
mod p076_global_hashmap_enumerator_frame_refs;
mod p078_global_rgctx_preambles;
mod p080_global_struct_return_default;
mod p081_global_query_element_locals;
mod p083_audio_guid_data4;
mod p084_global_frame_zero_stores;
mod p085_global_interface_dispatch_calls;
mod p086_global_nullable_has_value;
mod p087_global_save_scope_components;
mod p100_global_object_cast_self_receivers;
mod p105_global_struct_bits_named;
mod p107_global_unused_absolute_loads;
mod p110_global_enumerator_landing_pad_staging;
mod p114_global_rgctx_init_guards;

use crate::native::{NativeCtx, PatchEntry};
use crate::vfs::SourceTree;
use anyhow::Result;

macro_rules! wrap_no_gate {
    ($fn_path:path) => {{
        fn wrapped(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
            $fn_path(tree, ctx)
        }
        PatchEntry {
            func: wrapped,
            needs_gate: false,
        }
    }};
}

pub fn lookup(filename: &str) -> Option<PatchEntry> {
    match filename {
        "051_global_shared_generic_pointer_calls.py" => {
            Some(wrap_no_gate!(p051_global_shared_generic_pointer_calls::run))
        }
        "052_global_object_new_ctor_splits.py" => {
            Some(wrap_no_gate!(p052_global_object_new_ctor_splits::run))
        }
        "060_Footlong_one_offs_1.py" => Some(wrap_no_gate!(p060_footlong_one_offs_1::run)),
        "061_global_inlined_math_round.py" => {
            Some(wrap_no_gate!(p061_global_inlined_math_round::run))
        }
        "062_global_ldftn_register_stores.py" => {
            Some(wrap_no_gate!(p062_global_ldftn_register_stores::run))
        }
        "063_global_finisher_ctor_type.py" => {
            Some(wrap_no_gate!(p063_global_finisher_ctor_type::run))
        }
        "065_burst_exception_registers.py" => {
            Some(wrap_no_gate!(p065_burst_exception_registers::run))
        }
        "066_global_fmod_try_get_event_description.py" => {
            Some(wrap_no_gate!(p066_audio_try_get_event::run))
        }
        "067_explicit_isystem_oncreate_setup.py" => {
            Some(wrap_no_gate!(p067_explicit_isystem_oncreate_setup::run))
        }
        "070_global_list_view_runtime_offsets.py" => {
            Some(wrap_no_gate!(p070_global_list_view_runtime_offsets::run))
        }
        "071_global_ife_enumerator_state_copy.py" => {
            Some(wrap_no_gate!(p071_global_ife_enumerator_state_copy::run))
        }
        "075_global_null_receiver_self_calls.py" => {
            Some(wrap_no_gate!(p075_global_null_receiver_self_calls::run))
        }
        "076_global_hashmap_enumerator_frame_refs.py" => {
            Some(wrap_no_gate!(p076_global_hashmap_enumerator_frame_refs::run))
        }
        "078_global_rgctx_preambles.py" => Some(wrap_no_gate!(p078_global_rgctx_preambles::run)),
        "080_global_struct_return_default.py" => {
            Some(wrap_no_gate!(p080_global_struct_return_default::run))
        }
        "081_global_query_element_locals.py" => {
            Some(wrap_no_gate!(p081_global_query_element_locals::run))
        }
        "083_global_fmod_guid_data4.py" => Some(wrap_no_gate!(p083_audio_guid_data4::run)),
        "084_global_frame_zero_stores.py" => {
            Some(wrap_no_gate!(p084_global_frame_zero_stores::run))
        }
        "085_global_interface_dispatch_calls.py" => {
            Some(wrap_no_gate!(p085_global_interface_dispatch_calls::run))
        }
        "086_global_nullable_has_value.py" => {
            Some(wrap_no_gate!(p086_global_nullable_has_value::run))
        }
        "087_global_save_scope_components.py" => {
            Some(wrap_no_gate!(p087_global_save_scope_components::run))
        }
        "100_global_object_cast_self_receivers.py" => {
            Some(wrap_no_gate!(p100_global_object_cast_self_receivers::run))
        }
        "105_global_struct_bits_named.py" => {
            Some(wrap_no_gate!(p105_global_struct_bits_named::run))
        }
        "107_global_unused_absolute_loads.py" => {
            Some(wrap_no_gate!(p107_global_unused_absolute_loads::run))
        }
        "110_global_enumerator_landing_pad_staging.py" => {
            Some(wrap_no_gate!(p110_global_enumerator_landing_pad_staging::run))
        }
        "114_global_rgctx_init_guards.py" => {
            Some(wrap_no_gate!(p114_global_rgctx_init_guards::run))
        }
        _ => None,
    }
}

pub fn count_registered() -> usize {
    26
}

/// Replace all matches of a `fancy_regex::Regex` using a callback and return `(new_text, count)`.
pub(super) fn fancy_subn<F>(re: &fancy_regex::Regex, text: &str, mut f: F) -> (String, usize)
where
    F: FnMut(&fancy_regex::Captures<'_>) -> String,
{
    fancy_subn_count(re, text, usize::MAX, |c| f(c))
}

/// Replace up to `max` matches of a `fancy_regex::Regex` using a callback and return `(new_text, count)`.
pub(super) fn fancy_subn_count<F>(
    re: &fancy_regex::Regex,
    text: &str,
    max: usize,
    mut f: F,
) -> (String, usize)
where
    F: FnMut(&fancy_regex::Captures<'_>) -> String,
{
    if max == 0 {
        return (text.to_string(), 0);
    }
    let mut out = String::new();
    let mut last = 0usize;
    let mut pos = 0usize;
    let mut count = 0usize;
    while count < max {
        match re.captures_from_pos(text, pos) {
            Ok(Some(caps)) => {
                let m = caps.get(0).unwrap();
                out.push_str(&text[last..m.start()]);
                out.push_str(&f(&caps));
                last = m.end();
                count += 1;
                if m.end() == m.start() {
                    if let Some(ch) = text[m.end()..].chars().next() {
                        pos = m.end() + ch.len_utf8();
                    } else {
                        break;
                    }
                } else {
                    pos = m.end();
                }
            }
            Ok(None) => break,
            Err(e) => panic!("fancy_regex runtime error: {e} (pattern: {})", re.as_str()),
        }
    }
    if count == 0 {
        return (text.to_string(), 0);
    }
    out.push_str(&text[last..]);
    (out, count)
}

/// Replace all matches of a `regex::Regex` using a callback and return `(new_text, count)`.
pub(super) fn regex_subn<F>(re: &regex::Regex, text: &str, mut f: F) -> (String, usize)
where
    F: FnMut(&regex::Captures<'_>) -> String,
{
    let mut out = String::new();
    let mut last = 0usize;
    let mut count = 0usize;
    for caps in re.captures_iter(text) {
        let m = caps.get(0).unwrap();
        out.push_str(&text[last..m.start()]);
        out.push_str(&f(&caps));
        last = m.end();
        count += 1;
    }
    if count == 0 {
        return (text.to_string(), 0);
    }
    out.push_str(&text[last..]);
    (out, count)
}

/// Collect byte spans `(start, end)` for all matches of a `fancy_regex::Regex`.
#[allow(dead_code)]
pub(super) fn fancy_find_all(re: &fancy_regex::Regex, text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    loop {
        let m = match re.find_from_pos(text, pos) {
            Ok(Some(m)) => m,
            Ok(None) => break,
            Err(e) => panic!("fancy_regex runtime error: {e} (pattern: {})", re.as_str()),
        };
        out.push((m.start(), m.end()));
        if m.end() == m.start() {
            if let Some(ch) = text[m.end()..].chars().next() {
                pos = m.end() + ch.len_utf8();
            } else {
                break;
            }
        } else {
            pos = m.end();
        }
    }
    out
}

/// Return the byte index up to `max_chars` Unicode characters after `start`.
pub(super) fn end_chars_after(s: &str, start: usize, max_chars: usize) -> usize {
    match s[start..].char_indices().nth(max_chars) {
        Some((off, _)) => start + off,
        None => s.len(),
    }
}

/// Return the byte index up to `max_chars` Unicode characters before `end`.
pub(super) fn start_chars_before(s: &str, end: usize, max_chars: usize) -> usize {
    match s[..end].char_indices().rev().nth(max_chars) {
        Some((idx, ch)) => idx + ch.len_utf8(),
        None => 0,
    }
}

/// Count `\n` bytes in a string slice.
pub(super) fn count_newlines(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'\n').count()
}
