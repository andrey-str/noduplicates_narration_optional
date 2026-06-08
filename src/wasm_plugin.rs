//! Minimal `wasm_plugin_main!` shim until `rustledger-plugin-types` publishes
//! the `guest` feature on crates.io. Matches the upstream macro in
//! https://rustledger.github.io/guides/custom-plugins.html

#![allow(unsafe_code)]

use rmp_serde::from_slice;
use rustledger_plugin_types::PluginInput;

pub(crate) fn pack_output(bytes: Vec<u8>) -> u64 {
    let len = u32::try_from(bytes.len()).expect("output length must fit in u32");
    let ptr = u32::try_from(bytes.as_ptr() as usize)
        .expect("guest pointer must fit in u32 — this function is for wasm32 targets");
    std::mem::forget(bytes);
    (u64::from(ptr) << 32) | u64::from(len)
}

pub(crate) unsafe fn decode_input(ptr: u32, len: u32) -> Result<PluginInput, rmp_serde::decode::Error> {
    let input_bytes = std::slice::from_raw_parts(ptr as *const u8, len as usize);
    from_slice(input_bytes)
}

macro_rules! wasm_plugin_main {
    (
        process: $process:expr $(,)?
    ) => {
        #[cfg_attr(target_arch = "wasm32", unsafe(export_name = "alloc"))]
        pub extern "C" fn __wasm_plugin_alloc(size: u32) -> *mut u8 {
            let mut buf = ::std::vec::Vec::<u8>::with_capacity(size as usize);
            let ptr = buf.as_mut_ptr();
            ::std::mem::forget(buf);
            ptr
        }

        #[cfg_attr(target_arch = "wasm32", unsafe(export_name = "process"))]
        pub extern "C" fn __wasm_plugin_process(ptr: u32, len: u32) -> u64 {
            let process_fn: fn(rustledger_plugin_types::PluginInput) -> rustledger_plugin_types::PluginOutput =
                $process;
            let input: rustledger_plugin_types::PluginInput =
                unsafe { $crate::wasm_plugin::decode_input(ptr, len) }
                    .expect("process input decode");
            let output: rustledger_plugin_types::PluginOutput = process_fn(input);
            let bytes = rmp_serde::to_vec(&output).expect("process output encode");
            $crate::wasm_plugin::pack_output(bytes)
        }
    };
}

pub(crate) use wasm_plugin_main;
