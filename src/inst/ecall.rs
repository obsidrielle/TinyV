use crate::emulator::Emulator;
use crate::inst::Inst;

#[repr(u32)]
#[derive(Debug)]
pub enum Ecall {
    Exit = 0xFFFF0000,
    Write = 0xFFFF0008,
}

impl TryFrom<u32> for Ecall {
    type Error = String;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        todo!()
    }
}

impl Ecall {
    pub fn handle_exit(emu: &mut Emulator) {
        let exit_code = emu.register_value(10);
        println!("[SYSTEM CALL EXIT]: Program exited with code: {exit_code}");
        std::process::exit(0)
    }

    pub fn handle_write(emu: &mut Emulator) {
        let fd = emu.register_value(10);
        let buf_addr = emu.register_value(11);
        let count = emu.register_value(12);

        println!("buf addr: {buf_addr:x}");
        // 1 -> stdout
        // 2 -> stderr
        if fd == 1 || fd == 2 {
            let mem_index = (buf_addr as usize) - emu.base;
            let bytes = &emu.memory[mem_index .. mem_index + count as usize];

            use std::io::{self, Write};
            io::stdout().write_all(bytes).unwrap();
            io::stdout().flush().unwrap();

            // the returned value a0 is the bytes have been written.
            *emu.register_mut(10) = count;
            return;
        }

        println!("[SYSTEM CALL WRITE]: Unhandled file descriptor: {fd}");
        *emu.register_mut(10) = u32::MAX;
    }
}