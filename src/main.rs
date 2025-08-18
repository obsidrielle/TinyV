use std::env::args;
use std::fs;
use crate::emulator::Emulator;

pub mod inst;
mod emulator;
mod trap;
mod csr;

pub const ABI_NAMES: [&str; 32] = [
    "zero", //  x0  | Hard-wired zero           | --
    "ra",   //  x1  | Return address            | Caller-saved
    "sp",   //  x2  | Stack pointer             | Callee-saved
    "gp",   //  x3  | Global pointer            | --
    "tp",   //  x4  | Thread pointer            | --
    "t0",   //  x5  | Temporary register 0      | Caller-saved
    "t1",   //  x6  | Temporary register 1      | Caller-saved
    "t2",   //  x7  | Temporary register 2      | Caller-saved
    "s0",   //  x8  | Saved register 0 / Frame pointer | Callee-saved
    "s1",   //  x9  | Saved register 1          | Callee-saved
    "a0",   // x10  | Argument 0 / Return value 0 | Caller-saved
    "a1",   // x11  | Argument 1 / Return value 1 | Caller-saved
    "a2",   // x12  | Argument 2                | Caller-saved
    "a3",   // x13  | Argument 3                | Caller-saved
    "a4",   // x14  | Argument 4                | Caller-saved
    "a5",   // x15  | Argument 5                | Caller-saved
    "a6",   // x16  | Argument 6                | Caller-saved
    "a7",   // x17  | Argument 7                | Caller-saved
    "s2",   // x18  | Saved register 2          | Callee-saved
    "s3",   // x19  | Saved register 3          | Callee-saved
    "s4",   // x20  | Saved register 4          | Callee-saved
    "s5",   // x21  | Saved register 5          | Callee-saved
    "s6",   // x22  | Saved register 6          | Callee-saved
    "s7",   // x23  | Saved register 7          | Callee-saved
    "s8",   // x24  | Saved register 8          | Callee-saved
    "s9",   // x25  | Saved register 9          | Callee-saved
    "s10",  // x26  | Saved register 10         | Callee-saved
    "s11",  // x27  | Saved register 11         | Callee-saved
    "t3",   // x28  | Temporary register 3      | Caller-saved
    "t4",   // x29  | Temporary register 4      | Caller-saved
    "t5",   // x30  | Temporary register 5      | Caller-saved
    "t6",   // x31  | Temporary register 6      | Caller-saved
];

fn main() -> anyhow::Result<()> {
    let args = args().collect::<Vec<_>>();

    let mut emulator = Emulator::new(0x8000_0000, 128 * 1024 * 1024);
    let elf_data = fs::read(&args[1])?;

    println!("loaded {}", &args[1]);
    emulator.load_elf(&elf_data)?;
    emulator.execute();
    Ok(())
}
