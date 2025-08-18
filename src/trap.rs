#[derive(Debug)]
pub enum Trap {
    IllegalInstruction(u32),
    EcallFromUMode,
}

