use radguard::Decompiler;

const SAMPLE_DEX: &[u8] = include_bytes!("fixtures/sample.dex");

fn put_u32(buf: &mut [u8], off: usize, value: u32) {
    buf[off..off + 4].copy_from_slice(&value.to_le_bytes());
}

fn make_signed_static_value_dex() -> Vec<u8> {
    let strings: &[&[u8]] = &[b"I", b"J", b"Ltest/Signs;", b"NEG_INT", b"NEG_LONG"];
    let mut buf = vec![0u8; 0x70];
    let string_ids = buf.len();
    buf.resize(buf.len() + strings.len() * 4, 0);
    let type_ids = buf.len();
    for str_idx in [0u32, 1, 2] {
        buf.extend_from_slice(&str_idx.to_le_bytes());
    }
    let field_ids = buf.len();
    // NEG_INT: class=2, type=0 (I), name=3
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&3u32.to_le_bytes());
    // NEG_LONG: class=2, type=1 (J), name=4
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&4u32.to_le_bytes());

    let class_defs = buf.len();
    buf.resize(buf.len() + 32, 0);
    let data_off = buf.len();

    for (idx, s) in strings.iter().enumerate() {
        let off = buf.len() as u32;
        put_u32(&mut buf, string_ids + idx * 4, off);
        buf.push(s.len() as u8);
        buf.extend_from_slice(s);
        buf.push(0);
    }

    let class_data_off = buf.len() as u32;
    // static_fields=2, instance=0, direct=0, virtual=0
    // field 0 (diff 0), public static final (0x19)
    // field 1 (diff 1), public static final (0x19)
    buf.extend_from_slice(&[2, 0, 0, 0, 0, 0x19, 1, 0x19]);

    let static_values_off = buf.len() as u32;
    // encoded_array of 2 items:
    //   VALUE_INT  (0x04), value_arg=0 (1 byte): 0xff -> -1
    //   VALUE_LONG (0x06), value_arg=0 (1 byte): 0xff -> -1L
    buf.extend_from_slice(&[2, 0x04, 0xff, 0x06, 0xff]);

    // class_def_item
    put_u32(&mut buf, class_defs, 2); // class_idx = Ltest/Signs;
    put_u32(&mut buf, class_defs + 4, 1); // public
    put_u32(&mut buf, class_defs + 8, u32::MAX); // no superclass
    put_u32(&mut buf, class_defs + 16, u32::MAX); // no source file
    put_u32(&mut buf, class_defs + 24, class_data_off);
    put_u32(&mut buf, class_defs + 28, static_values_off);

    let file_size = buf.len() as u32;
    buf[..8].copy_from_slice(b"dex\n035\0");
    put_u32(&mut buf, 0x20, file_size);
    put_u32(&mut buf, 0x24, 0x70);
    put_u32(&mut buf, 0x28, 0x1234_5678);
    put_u32(&mut buf, 0x38, strings.len() as u32);
    put_u32(&mut buf, 0x3c, string_ids as u32);
    put_u32(&mut buf, 0x40, 3);
    put_u32(&mut buf, 0x44, type_ids as u32);
    put_u32(&mut buf, 0x50, 2);
    put_u32(&mut buf, 0x54, field_ids as u32);
    put_u32(&mut buf, 0x60, 1);
    put_u32(&mut buf, 0x64, class_defs as u32);
    put_u32(&mut buf, 0x68, file_size - data_off as u32);
    put_u32(&mut buf, 0x6c, data_off as u32);
    buf
}

#[test]
fn negative_int_and_long_encoded_values_are_sign_extended() {
    let dex = make_signed_static_value_dex();
    let out = Decompiler::parse(&dex)
        .unwrap()
        .decompile_class("Ltest/Signs;")
        .unwrap()
        .unwrap();
    assert!(
        out.source.contains("NEG_INT = -1;"),
        "expected -1 in:\n{}",
        out.source
    );
    assert!(
        out.source.contains("NEG_LONG = -1L;"),
        "expected -1L in:\n{}",
        out.source
    );
}

#[test]
fn skeleton_mode_emits_signatures_without_bodies() {
    let decompiler = Decompiler::parse(SAMPLE_DEX).unwrap();
    let skeleton = decompiler
        .decompile_class_skeleton("Lkotlinx/coroutines/flow/AbstractFlow$collect$1;")
        .unwrap()
        .unwrap();
    assert!(skeleton.source.contains("class AbstractFlow$collect$1"));
    assert!(skeleton.source.contains("invokeSuspend("));
    assert!(skeleton.source.contains(");"));
    assert!(!skeleton.source.contains("return "));
}

#[test]
fn method_filter_decompiles_only_requested_methods() {
    let decompiler = Decompiler::parse(SAMPLE_DEX).unwrap();
    let filtered = decompiler
        .decompile_class_methods(
            "Lkotlinx/coroutines/flow/AbstractFlow$collect$1;",
            &["invokeSuspend"],
        )
        .unwrap()
        .unwrap();
    assert!(filtered.source.contains("invokeSuspend("));
    assert!(!filtered.source.contains("public AbstractFlow$collect$1("));
}
