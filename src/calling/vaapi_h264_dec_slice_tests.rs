// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Slice headers as a peer may send them, without a GPU: every part of a
//! header read into what the driver is given, and headers that are cut
//! short, name values out of range or carry Exp-Golomb codes that don't
//! fit refused (never read past their end, never wrapped into range).

use super::*;

/// The baseline stream's SPS and PPS, with what these headers need set:
/// frame_num in 4 bits, the order count's LSBs in 6, QP 26 at the start,
/// one reference in each list by default and no optional part (each test
/// turns on the ones it sends).
fn params() -> (Sps, Pps) {
    let aus = fixture("baseline_cavlc.h264");
    let nals = split_annexb(&aus[0]);
    let mut sps = parse_sps(&unescape(nals[0])).unwrap();
    let mut pps = parse_pps(&unescape(nals[1]), &|_| Some(sps.clone())).unwrap();
    sps.log2_max_frame_num = 4;
    sps.poc_type = 0;
    sps.log2_max_poc_lsb = 6;
    pps.pic_init_qp_minus26 = 0;
    pps.cabac = false;
    pps.bottom_field_pic_order = false;
    pps.num_ref_idx_default = [1, 1];
    pps.weighted_pred = false;
    pps.weighted_bipred_idc = 0;
    pps.deblocking_control = false;
    pps.redundant_pic_cnt_present = false;
    (sps, pps)
}

/// A slice header: the NAL header byte, then what `body` writes. Returns
/// the RBSP (with its stop bit) and the bits before the stop bit.
fn header(nal: u8, body: impl FnOnce(&mut TestBits)) -> (Vec<u8>, usize) {
    let mut w = TestBits::default();
    w.bits(nal as u32, 8);
    body(&mut w);
    let n = w.n;
    (w.finish(), n)
}

/// An Exp-Golomb code too long for 32 bits: 32 zeros, then a one.
fn overlong(w: &mut TestBits) {
    w.bits(0, 32);
    w.bits(1, 1);
}

/// A non-IDR reference P slice with every optional part: the bottom
/// field's order count, a redundant count, its own number of references,
/// reordering of list 0, weighted prediction, memory management of each
/// kind, CABAC and the deblocking filter's offsets.
fn every_part_of_a_p_slice(pps_id: u8) -> impl FnOnce(&mut TestBits) {
    move |w: &mut TestBits| {
        w.ue(3); // first_mb_in_slice
        w.ue(5); // slice_type: P (all slices of the picture)
        w.ue(pps_id as u32);
        w.bits(9, 4); // frame_num
        w.bits(37, 6); // pic_order_cnt_lsb
        w.se(-3); // delta_pic_order_cnt_bottom
        w.ue(2); // redundant_pic_cnt
        w.bits(1, 1); // num_ref_idx_active_override_flag
        w.ue(2); // three references in list 0
        w.bits(1, 1); // ref_pic_list_modification_flag_l0
        for (idc, v) in [(0, 4), (1, 2), (2, 15)] {
            w.ue(idc);
            w.ue(v);
        }
        w.ue(3);
        // pred_weight_table: denominators, then per reference.
        w.ue(5);
        w.ue(3);
        w.bits(1, 1);
        w.se(-4);
        w.se(7);
        w.bits(1, 1);
        for v in [1, -2, 3, -4] {
            w.se(v);
        }
        w.bits(0, 2); // reference 1: neither
        w.bits(1, 1);
        w.se(127);
        w.se(-128);
        w.bits(0, 1);
        // dec_ref_pic_marking: adaptive.
        w.bits(1, 1);
        for (op, args) in [
            (1, &[15][..]),
            (2, &[16]),
            (3, &[5, 15]),
            (4, &[16]),
            (5, &[]),
            (6, &[1]),
        ] {
            w.ue(op);
            for &a in args {
                w.ue(a);
            }
        }
        w.ue(0);
        w.ue(2); // cabac_init_idc
        w.se(-5); // slice_qp_delta
        w.ue(0); // deblocking on
        w.se(-6);
        w.se(6);
    }
}

#[test]
fn every_part_of_a_p_slice_header_reaches_what_the_driver_gets() {
    let (sps, mut pps) = params();
    pps.bottom_field_pic_order = true;
    pps.redundant_pic_cnt_present = true;
    pps.weighted_pred = true;
    pps.cabac = true;
    pps.deblocking_control = true;
    let (rbsp, bits) = header(0x41, every_part_of_a_p_slice(pps.id));
    let h = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    assert!(!h.idr());
    assert_eq!((h.nal_type, h.nal_ref_idc, h.first_mb), (1, 2, 3));
    assert_eq!((h.kind, h.frame_num, h.poc_lsb), (SliceKind::P, 9, 37));
    assert_eq!((h.delta_poc_bottom, h.redundant_pic_cnt), (-3, 2));
    assert_eq!(h.num_ref_idx, [3, 0]);
    assert_eq!(h.modifications, [vec![(0, 4), (1, 2), (2, 15)], vec![]]);
    let w = h.weights.as_ref().expect("weights");
    assert_eq!((w.luma_denom, w.chroma_denom), (5, 3));
    assert_eq!((w.luma_flag, w.chroma_flag), ([true, false], [true, false]));
    // A reference without its own weight has the default: 1 << denominator.
    assert_eq!(w.luma[0], vec![(-4, 7), (32, 0), (127, -128)]);
    assert_eq!(
        w.chroma[0],
        vec![[(1, -2), (3, -4)], [(8, 0), (8, 0)], [(8, 0), (8, 0)]]
    );
    assert!(w.luma[1].is_empty() && w.chroma[1].is_empty());
    let ops: Vec<(u32, u32, u32)> = h
        .mmco
        .as_ref()
        .expect("memory management")
        .iter()
        .map(|m| (m.op, m.a, m.b))
        .collect();
    assert_eq!(
        ops,
        [
            (1, 15, 0),
            (2, 16, 0),
            (3, 5, 15),
            (4, 16, 0),
            (5, 0, 0),
            (6, 1, 0)
        ]
    );
    assert_eq!((h.cabac_init_idc, h.slice_qp_delta), (2, -5));
    assert_eq!(
        (
            h.disable_deblocking_filter_idc,
            h.alpha_c0_offset_div2,
            h.beta_offset_div2
        ),
        (0, -6, 6)
    );
    assert_eq!(
        h.data_bit_offset, bits,
        "the slice data starts after the header"
    );
}

#[test]
fn a_b_slice_reads_both_lists_and_their_weights() {
    let (sps, mut pps) = params();
    pps.weighted_bipred_idc = 1;
    pps.cabac = true;
    pps.deblocking_control = true;
    let id = pps.id;
    // Not a reference (nal_ref_idc 0): no marking follows.
    let (rbsp, bits) = header(0x01, |w| {
        w.ue(0);
        w.ue(6); // B
        w.ue(id as u32);
        w.bits(2, 4);
        w.bits(4, 6);
        w.bits(1, 1); // direct_spatial_mv_pred_flag
        w.bits(1, 1);
        w.ue(1); // two in list 0
        w.ue(0); // one in list 1
        w.bits(0, 1); // list 0 as it is
        w.bits(1, 1); // list 1 reordered
        w.ue(0);
        w.ue(0);
        w.ue(3);
        w.ue(0);
        w.ue(1);
        w.bits(0, 2); // list 0, reference 0: defaults
        w.bits(1, 1);
        w.se(2);
        w.se(-1);
        w.bits(0, 1);
        w.bits(0, 1); // list 1, reference 0: chroma only
        w.bits(1, 1);
        for v in [-128, 127, 0, 5] {
            w.se(v);
        }
        w.ue(1); // cabac_init_idc
        w.se(0);
        w.ue(1); // deblocking off: no offsets follow
    });
    let h = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    assert_eq!((h.kind, h.nal_ref_idc), (SliceKind::B, 0));
    assert!(h.direct_spatial);
    assert_eq!(h.num_ref_idx, [2, 1]);
    assert_eq!(h.modifications, [vec![], vec![(0, 0)]]);
    let w = h.weights.as_ref().unwrap();
    assert_eq!((w.luma_flag, w.chroma_flag), ([true, false], [false, true]));
    assert_eq!(w.luma, [vec![(1, 0), (2, -1)], vec![(1, 0)]]);
    assert_eq!(w.chroma[1], vec![[(-128, 127), (0, 5)]]);
    assert!(h.mmco.is_none());
    assert_eq!(
        (h.disable_deblocking_filter_idc, h.alpha_c0_offset_div2),
        (1, 0)
    );
    assert_eq!(h.data_bit_offset, bits);
    // With weighted_bipred_idc 2 (implicit) the stream sends no table.
    pps.weighted_bipred_idc = 2;
    let (rbsp, _) = header(0x01, |w| {
        w.ue(0);
        w.ue(1);
        w.ue(id as u32);
        w.bits(2, 4);
        w.bits(4, 6);
        w.bits(0, 1);
        w.bits(0, 3); // defaults, nothing reordered
        w.ue(0);
        w.se(0);
        w.ue(1);
    });
    let h = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    assert!(h.weights.is_none() && !h.direct_spatial);
    assert_eq!(h.num_ref_idx, pps.num_ref_idx_default);
}

#[test]
fn an_idr_slice_with_order_count_type_1_reads_its_deltas_and_flags() {
    let (mut sps, mut pps) = params();
    sps.poc_type = 1;
    sps.delta_pic_order_always_zero = false;
    pps.bottom_field_pic_order = true;
    pps.deblocking_control = true;
    let id = pps.id;
    let (rbsp, bits) = header(0x65, |w| {
        w.ue(0);
        w.ue(7); // I
        w.ue(id as u32);
        w.bits(0, 4);
        w.ue(65535); // idr_pic_id
        w.se(-9);
        w.se(4);
        w.bits(1, 1); // no_output_of_prior_pics
        w.bits(1, 1); // long_term_reference
        w.se(0);
        w.ue(2);
        w.se(1);
        w.se(-1);
    });
    let h = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    assert!(h.idr());
    assert_eq!(
        (h.kind, h.idr_pic_id, h.delta_poc),
        (SliceKind::I, 65535, [-9, 4])
    );
    assert!(h.no_output_of_prior_pics && h.long_term_reference);
    assert!(h.mmco.is_none() && h.weights.is_none());
    assert_eq!(h.num_ref_idx, [0, 0]);
    assert_eq!(
        (
            h.disable_deblocking_filter_idc,
            h.alpha_c0_offset_div2,
            h.beta_offset_div2
        ),
        (2, 1, -1)
    );
    assert_eq!(h.data_bit_offset, bits);
    // delta_pic_order_always_zero: no deltas are sent.
    sps.delta_pic_order_always_zero = true;
    let (rbsp, _) = header(0x65, |w| {
        w.ue(0);
        w.ue(2);
        w.ue(id as u32);
        w.bits(0, 4);
        w.ue(0);
        w.bits(0, 2);
        w.se(0);
        w.ue(1);
    });
    assert_eq!(
        parse_slice_header(&rbsp, &sps, &pps).unwrap().delta_poc,
        [0, 0]
    );
}

#[test]
fn a_header_cut_short_anywhere_is_refused() {
    let (sps, mut pps) = params();
    pps.bottom_field_pic_order = true;
    pps.redundant_pic_cnt_present = true;
    pps.weighted_pred = true;
    pps.cabac = true;
    pps.deblocking_control = true;
    let (rbsp, bits) = header(0x41, every_part_of_a_p_slice(pps.id));
    assert!(parse_slice_header(&rbsp, &sps, &pps).is_ok());
    // Every cut that ends before the header does: refused, never read
    // past (the last field ends in the last byte before the stop bit's).
    for n in 1..bits.div_ceil(8) {
        assert_eq!(
            parse_slice_header(&rbsp[..n], &sps, &pps).err(),
            Some(ParseError::Invalid),
            "cut to {n} bytes"
        );
    }
    // A slice NAL unit of its header byte alone.
    assert!(parse_slice_header(&[0x65], &sps, &pps).is_err());
}

/// The P slice's header up to its reference list modification flag, then
/// `rest`.
fn p_slice(pps_id: u8, rest: impl FnOnce(&mut TestBits)) -> Vec<u8> {
    header(0x41, |w| {
        w.ue(0);
        w.ue(0);
        w.ue(pps_id as u32);
        w.bits(1, 4);
        w.bits(2, 6);
        w.bits(0, 1); // no override
        rest(w);
    })
    .0
}

/// What ends a P slice's header after its weight table, with `params()`'s
/// PPS: no memory management, and the QP as it is.
fn end_after_weights(w: &mut TestBits) {
    w.bits(0, 1);
    w.se(0);
}

/// Each refusal below has a header that would parse whole without the
/// check (the controls next to it parse), so it is the value, not the
/// header running out, that refuses it.
fn refused(rbsp: &[u8], sps: &Sps, pps: &Pps, what: &str) {
    assert_eq!(
        parse_slice_header(rbsp, sps, pps).err(),
        Some(ParseError::Invalid),
        "{what}"
    );
}

#[test]
fn slice_types_past_9_and_overlong_codes_are_refused() {
    let (sps, pps) = params();
    let id = pps.id;
    // SP and SI aren't taken; 10 and over don't exist (10 would read as a
    // P slice whole: the header after it is complete).
    let typed = |ty: u32| {
        header(0x41, |w| {
            w.ue(0);
            w.ue(ty);
            w.ue(id as u32);
            w.bits(1, 4);
            w.bits(2, 6);
            w.bits(0, 2);
            end_after_weights(w);
        })
        .0
    };
    assert!(parse_slice_header(&typed(5), &sps, &pps).is_ok());
    for ty in [3, 8, 4, 9] {
        let r = parse_slice_header(&typed(ty), &sps, &pps);
        assert!(matches!(r, Err(ParseError::Unsupported(_))), "type {ty}");
    }
    refused(&typed(10), &sps, &pps, "slice type 10");
    // Overlong codes where the header starts.
    let (rbsp, _) = header(0x41, overlong);
    refused(&rbsp, &sps, &pps, "an overlong first_mb_in_slice");
    let (rbsp, _) = header(0x41, |w| {
        w.ue(0);
        overlong(w);
    });
    refused(&rbsp, &sps, &pps, "an overlong slice type");
    let rbsp = p_slice(id, |w| {
        w.bits(1, 1);
        w.ue(0);
        overlong(w);
    });
    refused(&rbsp, &sps, &pps, "an overlong reordering value");
    let rbsp = p_slice(id, |w| {
        w.bits(1, 1);
        w.ue(0);
        w.ue(0);
        // (The data ends without the list's end.)
    });
    refused(&rbsp, &sps, &pps, "a reordering list without its end");
}

#[test]
fn more_than_16_references_are_refused() {
    let (sps, pps) = params();
    let id = pps.id;
    let counted = |n: u32| {
        header(0x41, |w| {
            w.ue(0);
            w.ue(0);
            w.ue(id as u32);
            w.bits(1, 4);
            w.bits(2, 6);
            w.bits(1, 1);
            w.ue(n);
            w.bits(0, 1);
            end_after_weights(w);
        })
        .0
    };
    assert_eq!(
        parse_slice_header(&counted(15), &sps, &pps)
            .unwrap()
            .num_ref_idx,
        [16, 0]
    );
    // 17, and the largest count a 32-bit code holds (whose +1 must not
    // wrap to 0).
    for n in [16, u32::MAX - 1] {
        refused(
            &counted(n),
            &sps,
            &pps,
            &format!("num_ref_idx_l0_active_minus1 {n}"),
        );
    }
    // A PPS whose default list is longer than a slice may use, with no
    // override in the slice.
    let plain = p_slice(id, |w| {
        w.bits(0, 1);
        end_after_weights(w);
    });
    let mut long = pps.clone();
    long.num_ref_idx_default = [16, 1];
    assert!(parse_slice_header(&plain, &sps, &long).is_ok());
    long.num_ref_idx_default = [17, 1];
    refused(&plain, &sps, &long, "a PPS's 17 references");
}

#[test]
fn reordering_past_what_a_list_can_name_is_refused() {
    let (sps, pps) = params();
    let id = pps.id;
    let reordered = |entries: &[(u32, u32)]| {
        p_slice(id, |w| {
            w.bits(1, 1);
            for &(idc, v) in entries {
                w.ue(idc);
                w.ue(v);
            }
            w.ue(3);
            end_after_weights(w);
        })
    };
    let h = parse_slice_header(&reordered(&[(0, 15), (1, 0), (2, 15)]), &sps, &pps).unwrap();
    assert_eq!(h.modifications[0], [(0, 15), (1, 0), (2, 15)]);
    assert!(parse_slice_header(&reordered(&[(0, 0); 34]), &sps, &pps).is_ok());
    // An idc past 3, a picture number past MaxPicNum (4-bit frame_num), more
    // entries than a list can name.
    refused(&reordered(&[(4, 0)]), &sps, &pps, "idc 4");
    refused(&reordered(&[(0, 16)]), &sps, &pps, "a value of 16");
    refused(&reordered(&[(0, 0); 35]), &sps, &pps, "35 entries");
}

#[test]
fn weights_past_their_ranges_are_refused() {
    let (sps, mut pps) = params();
    pps.weighted_pred = true;
    let id = pps.id;
    // One reference: denominators, its luma pair, its chroma pairs.
    let table =
        |luma: u32, chroma: u32, pair: Option<(i32, i32)>, chroma_pairs: Option<[i32; 4]>| {
            p_slice(id, move |w| {
                w.bits(0, 1);
                w.ue(luma);
                w.ue(chroma);
                w.bits(pair.is_some() as u32, 1);
                if let Some((a, b)) = pair {
                    w.se(a);
                    w.se(b);
                }
                w.bits(chroma_pairs.is_some() as u32, 1);
                for v in chroma_pairs.into_iter().flatten() {
                    w.se(v);
                }
                end_after_weights(w);
            })
        };
    let h = parse_slice_header(
        &table(7, 7, Some((127, -128)), Some([-128, 127, 0, 0])),
        &sps,
        &pps,
    )
    .unwrap();
    let w = h.weights.unwrap();
    assert_eq!(
        (w.luma[0][0], w.chroma[0][0]),
        ((127, -128), [(-128, 127), (0, 0)])
    );
    refused(
        &table(8, 0, None, None),
        &sps,
        &pps,
        "a luma denominator of 8",
    );
    refused(
        &table(0, 8, None, None),
        &sps,
        &pps,
        "a chroma denominator of 8",
    );
    refused(
        &table(0, 0, Some((128, 0)), None),
        &sps,
        &pps,
        "a weight of 128",
    );
    refused(
        &table(0, 0, Some((0, -129)), None),
        &sps,
        &pps,
        "an offset of -129",
    );
    refused(
        &table(0, 0, None, Some([0, 0, 300, 0])),
        &sps,
        &pps,
        "a chroma weight of 300",
    );
}

#[test]
fn memory_management_past_its_limits_is_refused() {
    let (sps, pps) = params();
    let id = pps.id;
    let marking = |ops: &[(u32, &[u32])]| {
        p_slice(id, |w| {
            w.bits(0, 1);
            w.bits(1, 1);
            for (op, args) in ops {
                w.ue(*op);
                for &a in *args {
                    w.ue(a);
                }
            }
            w.ue(0);
            w.se(0);
        })
    };
    // Each at its limit, and 66 operations, are taken.
    let ok: [(u32, &[u32]); 5] = [
        (1, &[15]),
        (2, &[16]),
        (3, &[15, 15]),
        (4, &[16]),
        (6, &[16]),
    ];
    assert_eq!(
        parse_slice_header(&marking(&ok), &sps, &pps)
            .unwrap()
            .mmco
            .unwrap()
            .len(),
        5
    );
    assert!(parse_slice_header(&marking(&[(5, &[][..]); 66]), &sps, &pps).is_ok());
    // An operation past 6, a difference past MaxPicNum, a long-term number
    // or index past 16, and more operations than can mean anything.
    for (what, ops) in [
        ("operation 7", vec![(7, &[][..])]),
        ("a difference of 16", vec![(1, &[16][..])]),
        ("a long-term number of 17", vec![(2, &[17][..])]),
        ("a long-term index of 16", vec![(3, &[0, 16][..])]),
        ("a long-term limit of 17", vec![(4, &[17][..])]),
        ("67 operations", vec![(5, &[][..]); 67]),
    ] {
        refused(&marking(&ops), &sps, &pps, what);
    }
}

#[test]
fn qp_cabac_and_filter_values_past_their_ranges_are_refused() {
    let (sps, mut pps) = params();
    pps.cabac = true;
    pps.deblocking_control = true;
    let id = pps.id;
    let tail = |cabac: u32, qp: Option<i32>, filter: (u32, i32, i32)| {
        p_slice(id, move |w| {
            w.bits(0, 2);
            w.ue(cabac);
            match qp {
                Some(q) => w.se(q),
                // 31 zeros and 31 ones: the largest code there is.
                None => {
                    w.bits(0, 31);
                    w.bits(1, 1);
                    w.bits(0x7FFF_FFFF, 31);
                }
            }
            w.ue(filter.0);
            if filter.0 != 1 {
                w.se(filter.1);
                w.se(filter.2);
            }
        })
    };
    assert!(parse_slice_header(&tail(2, Some(25), (2, 6, -6)), &sps, &pps).is_ok());
    assert!(parse_slice_header(&tail(0, Some(-26), (0, -6, 6)), &sps, &pps).is_ok());
    // CABAC's table past 2, QP past 0..51 (also from a code whose value
    // doesn't fit an i32's sum), the filter's mode and offsets.
    for (what, rbsp) in [
        ("cabac_init_idc 3", tail(3, Some(0), (0, 0, 0))),
        ("QP 52", tail(0, Some(26), (0, 0, 0))),
        ("QP -1", tail(0, Some(-27), (0, 0, 0))),
        ("the largest QP delta", tail(0, None, (0, 0, 0))),
        ("filter mode 3", tail(0, Some(0), (3, 0, 0))),
        ("alpha 7", tail(0, Some(0), (0, 7, 0))),
        ("beta -7", tail(0, Some(0), (0, 0, -7))),
    ] {
        refused(&rbsp, &sps, &pps, what);
    }
}

#[test]
fn a_slices_header_and_lists_become_its_slice_parameter() {
    let (sps, mut pps) = params();
    pps.bottom_field_pic_order = true;
    pps.redundant_pic_cnt_present = true;
    pps.weighted_pred = true;
    pps.cabac = true;
    pps.deblocking_control = true;
    let (rbsp, bits) = header(0x41, every_part_of_a_p_slice(pps.id));
    let hdr = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    let pic = |id: u32, idx: u32| VaPicture {
        picture_id: id,
        frame_idx: idx,
        flags: PIC_SHORT,
        top_poc: 2 * idx as i32,
        bottom_poc: 2 * idx as i32,
        reserved: [0; 4],
    };
    let s = Slice {
        hdr,
        nal: vec![0x41; 1234],
        l0: vec![pic(7, 8), NO_PICTURE, pic(9, 6)],
        l1: vec![],
    };
    let sp = slice_parameter(&s);
    assert_eq!((sp.data_size, sp.data_offset, sp.data_flag), (1234, 0, 0));
    assert_eq!(sp.data_bit_offset as usize, bits);
    assert_eq!((sp.first_mb_in_slice, sp.slice_type), (3, 0));
    assert_eq!(
        (
            sp.num_ref_idx_l0_active_minus1,
            sp.num_ref_idx_l1_active_minus1
        ),
        (2, 0)
    );
    assert_eq!((sp.cabac_init_idc, sp.slice_qp_delta), (2, -5));
    assert_eq!(
        (
            sp.disable_deblocking_filter_idc,
            sp.slice_alpha_c0_offset_div2,
            sp.slice_beta_offset_div2
        ),
        (0, -6, 6)
    );
    let ids = |l: &[VaPicture]| {
        l.iter()
            .map(|p| (p.picture_id, p.frame_idx, p.flags))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(&sp.ref_pic_list0[..4]),
        [
            (7, 8, PIC_SHORT),
            (INVALID_SURFACE, 0, PIC_INVALID),
            (9, 6, PIC_SHORT),
            (INVALID_SURFACE, 0, PIC_INVALID)
        ]
    );
    assert!(sp.ref_pic_list1.iter().all(|p| p.flags == PIC_INVALID));
    assert_eq!(
        (sp.luma_log2_weight_denom, sp.chroma_log2_weight_denom),
        (5, 3)
    );
    assert_eq!((sp.luma_weight_l0_flag, sp.chroma_weight_l0_flag), (1, 1));
    assert_eq!((sp.luma_weight_l1_flag, sp.chroma_weight_l1_flag), (0, 0));
    assert_eq!(sp.luma_weight_l0[..4], [-4, 32, 127, 0]);
    assert_eq!(sp.luma_offset_l0[..4], [7, 0, -128, 0]);
    assert_eq!(sp.chroma_weight_l0[..2], [[1, 3], [8, 8]]);
    assert_eq!(sp.chroma_offset_l0[..2], [[-2, -4], [0, 0]]);
    assert!(sp.luma_weight_l1.iter().all(|&v| v == 0));

    // A B slice: both lists, list 1's weights.
    pps.weighted_bipred_idc = 1;
    pps.weighted_pred = false;
    pps.bottom_field_pic_order = false;
    pps.redundant_pic_cnt_present = false;
    let id = pps.id;
    let (rbsp, _) = header(0x01, |w| {
        w.ue(0);
        w.ue(1);
        w.ue(id as u32);
        w.bits(2, 4);
        w.bits(4, 6);
        w.bits(0, 1);
        w.bits(1, 1);
        w.ue(0);
        w.ue(0);
        w.bits(0, 2);
        w.ue(2);
        w.ue(1);
        w.bits(0, 2);
        w.bits(1, 1);
        w.se(-3);
        w.se(9);
        w.bits(1, 1);
        for v in [4, -5, 6, -7] {
            w.se(v);
        }
        w.ue(0);
        w.se(0);
        w.ue(1);
    });
    let hdr = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    let sp = slice_parameter(&Slice {
        hdr,
        nal: rbsp.clone(),
        l0: vec![pic(1, 0)],
        l1: vec![pic(2, 1)],
    });
    assert_eq!((sp.slice_type, sp.direct_spatial_mv_pred_flag), (1, 0));
    assert_eq!(ids(&sp.ref_pic_list1[..1]), [(2, 1, PIC_SHORT)]);
    assert_eq!((sp.luma_weight_l0_flag, sp.luma_weight_l1_flag), (0, 1));
    assert_eq!(
        (
            sp.luma_weight_l0[0],
            sp.luma_weight_l1[0],
            sp.luma_offset_l1[0]
        ),
        (4, -3, 9)
    );
    assert_eq!(
        (sp.chroma_weight_l1[0], sp.chroma_offset_l1[0]),
        ([4, 6], [-5, -7])
    );
    assert_eq!(sp.chroma_weight_l0[0], [2, 2]);
    // An I slice: no lists, no weights.
    let (rbsp, _) = header(0x65, |w| {
        w.ue(0);
        w.ue(7);
        w.ue(id as u32);
        w.bits(0, 4);
        w.ue(0);
        w.bits(0, 6);
        w.bits(0, 2);
        w.se(0);
        w.ue(1);
    });
    let hdr = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    let sp = slice_parameter(&Slice {
        hdr,
        nal: rbsp,
        l0: vec![],
        l1: vec![],
    });
    assert_eq!(sp.slice_type, 2);
    assert_eq!(
        (sp.num_ref_idx_l0_active_minus1, sp.luma_weight_l0_flag),
        (0, 0)
    );
}
