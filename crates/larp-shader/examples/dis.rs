//! (swizz) A console shader container's native programs as GFX10 assembly: `dis FILE`.
//! For reading a program the layer patches by hash (`emit::by_hash`). With `DIS_PATCHED=1`, the
//! code as translated (`NativeProgram::patched_code`, the `LARP_*` switches applied).

fn main() {
    let path = std::env::args().nth(1).expect("dis FILE");
    let bytes = std::fs::read(&path).expect("read");
    let c = larp_shader::Container::parse(&bytes).expect("container");
    let part = c.part(larp_shader::FourCC::DXIL).expect("DXIL part");
    let programs = larp_shader::native::native_programs(part.data).expect("native programs");
    let patched = std::env::var_os("DIS_PATCHED").is_some_and(|v| v == "1");
    for mut p in programs {
        if patched {
            p.code = p.patched_code();
        }
        println!(
            "; stage {:?} wave64 {} vgprs {} code {} bytes fnv1a {:#018x}",
            p.stage,
            p.wave64,
            p.vgprs,
            p.code.len(),
            fnv(&p.code)
        );
        for u in &p.used {
            println!("; used {u:?}");
        }
        println!("; io {:?}", p.io);
        for i in larp_shader::gfx10::decode(&p.code).expect("decode") {
            let words: Vec<String> = i.words.iter().map(|w| format!("{w:08x}")).collect();
            println!("{:5x}: {:<60} ; {}", i.offset, i.text(p.wave64), words.join(" "));
        }
    }
}

fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= u64::from(x);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
