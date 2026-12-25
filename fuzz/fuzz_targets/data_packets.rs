// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| ost_fuzz::data_packets(data));
