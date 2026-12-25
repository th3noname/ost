// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

#![no_main]

// (Linux only, like the VA-API decoder; elsewhere the target is empty.)
#[cfg(target_os = "linux")]
libfuzzer_sys::fuzz_target!(|data: &[u8]| ost_fuzz::mjpeg_headers(data));
#[cfg(not(target_os = "linux"))]
libfuzzer_sys::fuzz_target!(|_data: &[u8]| {});
