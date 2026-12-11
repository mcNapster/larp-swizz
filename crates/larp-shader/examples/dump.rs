//! Translates each container file given and writes its DXIL beside it (`<file>.dxil`),
//! for `dxc -dumpbin` (swizz: reading what the hottest programs become).
fn main() {
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).expect("read");
        match larp_shader::emit::translate(&bytes) {
            Ok(h) => {
                std::fs::write(format!("{path}.dxil"), &h.dxil).expect("write");
                println!("{path}: {} B of DXIL", h.dxil.len());
            }
            Err(e) => println!("{path}: {e}"),
        }
    }
}
