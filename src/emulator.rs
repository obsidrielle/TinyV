use std::arch::x86_64::_mm256_castpd128_pd256;
use anyhow::anyhow;
use elf::abi::PT_LOAD;
use elf::ElfBytes;
use crate::csr::CSR;
use crate::inst::{sign_extend_x_to_32, take_u32_partial, Ecall, IInst, Inst, SInst};
use crate::trap::Trap;

pub struct Emulator {
    pub base: usize,
    registers: [u32; 32],
    csrs: [u32; 4096],
    pc: usize,
    pub memory: Vec<u8>,
    pub write_addr: usize,
}

macro_rules! r_inst_op {
    ($this:expr, $inst:expr, $op:tt) => {
        $this.registers[$inst.rd as usize] = $this.registers[$inst.rs1 as usize] $op $this.registers[$inst.rs2 as usize]
    };
}

macro_rules! i_inst_op {
    ($this:expr, $inst:expr, $imm: expr, $op:tt) => {
        {
            let imm = sign_extend_x_to_32($imm as u32, 12) as u32;
            let rs1 = $this.register_value($inst.rs1);
            *($this.register_mut($inst.rd)) = rs1 $op (imm);
        }
    }
}

macro_rules! i_inst_shift_op {
    ($this:expr, $inst:expr, $ty:ty, $op:tt) => {
        {
            let shamt = $inst.imm & 0x1F;
            let rs1_val = $this.register_value($inst.rs1);
            *($this.register_mut($inst.rd)) = ((rs1_val as $ty) $op shamt) as u32;
        }
    };
}

macro_rules! b_inst_op {
    ($this:expr, $inst:expr, $ty:ty, $op:tt) => {
        {
            let rs1 = $this.register_value($inst.rs1);
            let rs2 = $this.register_value($inst.rs2);
            if (rs1 as $ty) $op (rs2 as $ty) {
                let imm = sign_extend_x_to_32($inst.imm as u32, 13);
                $this.pc = $this.pc.wrapping_add(imm as usize);
                $this.pc = $this.pc.wrapping_sub(4);
            }
        }
    };
}

macro_rules! csr_inst_op {
    ($this:expr, $inst:expr, $ex:expr) => {
        {
            // inst.imm is csr index
            let t = $this.csrs[$inst.imm as usize];

        }
    };
}

macro_rules! from_bytes_ext {
    ($signed_ty:ty, $unsigned_ty:ty, $bytes:expr, $sign:expr) => {
        if $sign {
            <$signed_ty>::from_le_bytes($bytes.try_into().unwrap()) as i32 as u32
        } else {
            <$unsigned_ty>::from_le_bytes($bytes.try_into().unwrap()) as u32
        }
    };
}


impl Emulator {
    pub fn new(base: usize, mem_size: usize) -> Self {
        Self {
            base,
            registers: [0; 32],
            memory: vec![0; mem_size],
            csrs: [0; 4096],
            pc: 0,
            write_addr: 0,
        }
    }

    pub fn register_mut(&mut self, index: u8) -> &mut u32 {
        &mut self.registers[index as usize]
    }

    pub(crate) fn register_value(&self, index: u8) -> u32 {
        self.registers[index as usize]
    }

    fn load(&mut self, inst: IInst, length: usize, signed: bool) {
        let base = self.register_value(inst.rs1);
        let offset = sign_extend_x_to_32(inst.imm as u32, 12) as u32;
        let effective_addr = base.wrapping_add(offset);

        println!("effective addr: {effective_addr:x}");
        let addr = effective_addr.checked_sub(self.base as u32).expect("Memory access out of bounds") as usize;
        if self.memory.len() <= addr {
            self.memory.resize(addr + 1, 0);
        }

        let rd = &mut self.registers[inst.rd as usize];
        let bytes = &self.memory[addr..addr+length];
        match length {
            1 => *rd = from_bytes_ext!(i8, u8, bytes, signed),
            2 => *rd = from_bytes_ext!(i16, u16, bytes, signed),
            4 => *rd = from_bytes_ext!(i32, u32, bytes, signed),
            _ => panic!("unexpected length: {length}"),
        }
    }

    fn store(&mut self, inst: SInst, length: usize) {
        let base_addr = self.register_value(inst.rs1);
        let offset = sign_extend_x_to_32(inst.imm as u32, 12);
        let effective_addr = base_addr.wrapping_add(offset as u32);

        println!("effective addr: {effective_addr:x}");
        match effective_addr {
            0xFFFF0000 => {
                println!("Exit");
                Ecall::handle_exit(self);
                return;
            }
            0xFFFF0008 => {
                Ecall::handle_write(self);
                return;
            }
            _ => {}
        }

        let addr = (effective_addr as usize).checked_sub(self.base).expect("Memory access out of bounds");

        let rs2 = self.register_value(inst.rs2);
        let bytes = &rs2.to_le_bytes()[..length];

        if self.memory.len() <= addr + length {
            self.memory.resize(addr + length, 0);
        }

        let mem = &mut self.memory[addr..addr+length];
        mem.copy_from_slice(bytes)
    }

    fn execute_one_inst(&mut self, inst: Inst) -> Result<(), Trap> {
        match inst {
            Inst::ADD(inst) => r_inst_op!(self, inst, +),
            Inst::SUB(inst) => r_inst_op!(self, inst, -),
            Inst::SLL(inst) => {
                *self.register_mut(inst.rd) =
                    self.register_value(inst.rs1) << (self.register_value(inst.rs2) & 0b11111);
            }
            Inst::SLT(inst) => {
                *self.register_mut(inst.rd) =
                    ((self.register_value(inst.rs1) as i32) < self.register_value(inst.rs2) as i32) as u32;
            }
            Inst::SLTU(inst) => {
                *self.register_mut(inst.rd) =
                    (self.register_value(inst.rs1) < self.register_value(inst.rs2)) as u32;
            }
            Inst::SRL(inst) => {
                *self.register_mut(inst.rd) =
                    self.register_value(inst.rs1) >> (self.register_value(inst.rs2) & 0b11111);
            }
            Inst::SRA(inst) => {
                *self.register_mut(inst.rd) =
                    (self.register_value(inst.rs1) as i32 >> (self.register_value(inst.rs2) & 0b11111)) as u32
            }
            Inst::XOR(inst) => r_inst_op!(self, inst, ^),
            Inst::OR(inst) => r_inst_op!(self, inst, |),
            Inst::AND(inst) => r_inst_op!(self, inst, &),
            Inst::ADDI(inst) => {
                let imm = sign_extend_x_to_32(inst.imm as u32, 12) as u32;
                let rs1 = self.register_value(inst.rs1);
                *self.register_mut(inst.rd) = rs1.wrapping_add(imm);
            }
            Inst::SLTI(inst) => {
                let imm = sign_extend_x_to_32(inst.imm as u32, 12);
                *self.register_mut(inst.rd) =
                    ((self.register_value(inst.rs1) as i32) < imm) as u32
            }
            Inst::SLTIU(inst) => {
                let imm = sign_extend_x_to_32(inst.imm as u32, 12) as u32;
                *self.register_mut(inst.rd) =
                    (self.register_value(inst.rs1) < imm) as u32
            }
            Inst::XORI(inst) => i_inst_op!(self, inst, inst.imm, ^),
            Inst::ORI(inst) => i_inst_op!(self, inst, inst.imm, |),
            Inst::ANDI(inst) => i_inst_op!(self, inst, inst.imm, &),
            Inst::SLLI(inst) => i_inst_shift_op!(self, inst, u32, <<),
            Inst::SRLI(inst) => i_inst_shift_op!(self, inst, u32, >>),
            Inst::SRAI(inst) => i_inst_shift_op!(self, inst, i32, >>),
            Inst::LB(inst) => self.load(inst, 1, true),
            Inst::LH(inst) => self.load(inst, 2, true),
            Inst::LW(inst) => self.load(inst, 4, true),
            Inst::LBU(inst) => self.load(inst, 1, false),
            Inst::LHU(inst) => self.load(inst, 2, false),
            Inst::SB(inst) => self.store(inst, 1),
            Inst::SH(inst) => self.store(inst, 2),
            Inst::SW(inst) => self.store(inst, 4),
            Inst::BEQ(inst) => b_inst_op!(self, inst, u32, ==),
            Inst::BNE(inst) => b_inst_op!(self, inst, u32, !=),
            Inst::BLTU(inst) => b_inst_op!(self, inst, u32, <),
            Inst::BGE(inst) => b_inst_op!(self, inst, i32, >=),
            Inst::BGEU(inst) => b_inst_op!(self, inst, u32, >=),
            Inst::BLT(inst) => b_inst_op!(self, inst, i32, <),
            Inst::JAL(inst) => {
                *self.register_mut(inst.rd) = self.pc as u32 + 4;

                let offset = sign_extend_x_to_32(inst.imm, 21);
                self.pc = self.pc.wrapping_add(offset as usize);
                self.pc = self.pc.wrapping_sub(4);
            }
            Inst::JALR(inst) => {
                let link_addr = self.pc as u32 + 4;
                let rs1 = self.register_value(inst.rs1);
                let offset = sign_extend_x_to_32(inst.imm as u32, 12);

                let target_addr = rs1.wrapping_add(offset as u32) & !1;
                self.pc = (target_addr as usize).wrapping_sub(4);
                *self.register_mut(inst.rd) = link_addr;
            }
            Inst::LUI(inst) => *self.register_mut(inst.rd) = inst.imm << 12,
            Inst::AUIPC(inst) => *self.register_mut(inst.rd) = (self.pc as u32).wrapping_add(inst.imm << 12),
            Inst::ECALL => return Err(Trap::EcallFromUMode),
            Inst::EBREAK => self.execute_ebreak(),
            Inst::CSRRWI(inst) => {
                let t = self.csrs[inst.imm as usize];
                self.csrs[inst.imm as usize] = inst.rs1 as u32;

                // we can write inst.rd although rd is zero, because we will reset it.
                *self.register_mut(inst.rd) = t;
            }
            Inst::CSRRSI(inst) => {
                let t = self.csrs[inst.imm as usize];
                self.csrs[inst.imm as usize] = t | inst.rs1 as u32;
                *self.register_mut(inst.rd) = t;
            }
            Inst::CSRRCI(inst) => {
                let t = self.csrs[inst.imm as usize];
                self.csrs[inst.imm as usize] = t & !inst.rs1 as u32;
                *self.register_mut(inst.rd) = t;
            }
            Inst::CSRRW(inst) => {
                let t = self.csrs[inst.imm as usize];
                let rs1 = self.register_value(inst.rs1);
                self.csrs[inst.imm as usize] = rs1;
                *self.register_mut(inst.rd) = t;
            }
            Inst::CSRRS(inst) => {
                let t = self.csrs[inst.imm as usize];
                let rs1 = self.register_value(inst.rs1);
                self.csrs[inst.imm as usize] = t | rs1;
                *self.register_mut(inst.rd) = t;
            }
            Inst::CSRRC(inst) => {
                let t = self.csrs[inst.imm as usize];
                let rs1 = self.register_value(inst.rs1);
                self.csrs[inst.imm as usize] = t & !rs1;
                *self.register_mut(inst.rd) = t;
            }
            Inst::MRET(_) => self.recover_from_trap(),
        }

        self.pc = self.pc.wrapping_add(4);
        self.registers[0] = 0;
        Ok(())
    }

    fn write_csr(&mut self, csr: CSR, value: u32) {
        self.csrs[csr as usize] = value;
    }

    fn read_csr(&mut self, csr: CSR) -> u32 {
        self.csrs[csr as usize]
    }

    fn recover_from_trap(&mut self) {
        let return_pc = self.read_csr(CSR::Mepc);
        self.pc = return_pc as usize;
    }

    fn execute_ebreak(&mut self) {
        println!("ebreak");
    }

    pub(crate) fn load_elf(&mut self, elf_data: &[u8]) -> anyhow::Result<()> {
        let file = ElfBytes::<elf::endian::AnyEndian>::minimal_parse(elf_data)?;
        self.pc = file.ehdr.e_entry as usize;

        // fill all data segments.
        for phdr in file.segments().ok_or(anyhow!("Failed to get headers"))? {
            if phdr.p_type == PT_LOAD {
                let vaddr = phdr.p_vaddr as usize;
                let file_size = phdr.p_filesz as usize;
                let mem_size = phdr.p_memsz as usize;
                let offset_in_file = phdr.p_offset as usize;

                let mem_start_index = vaddr.checked_sub(self.base)
                    .ok_or(anyhow!("Program address is lower than emulator's memory base"))?;

                if self.memory.len() < mem_start_index + mem_size {
                    self.memory.resize(mem_start_index + mem_size, 0);
                }

                let data = &elf_data[offset_in_file .. offset_in_file + file_size];
                self.memory[mem_start_index .. mem_start_index + mem_size].copy_from_slice(data);
            }
        }

        Ok(())
    }

    fn handle_trap(&mut self, trap: Trap) {
        // save current pc when occurring interrupt.
        let trap_pc = self.pc;

        // record the cause into mcause.
        let cause_code = match trap {
            Trap::IllegalInstruction(_) => 2,
            Trap::EcallFromUMode => 8, // U-Mode ECALL
        };
        self.write_csr(CSR::Mcause, cause_code);

        // record current pc into mepc.
        self.write_csr(CSR::Mepc, trap_pc as u32);

        // (optional) record extra message into mtval.
        if let Trap::IllegalInstruction(inst_val) = trap {
            self.write_csr(CSR::Mtval, inst_val as u32);
        }

        // (optional) update the status of mstatus (skip).

        // get the handler's addr and jump to there.
        let handler_addr = self.read_csr(CSR::Mtvec);
        self.pc = handler_addr as usize;
    }

    pub fn disassemble(&self, start_addr: usize, count: usize) {
        println!("\n--- Disassembly of Memory ---");
        println!("Address      Hex          Instruction");
        println!("--------------------------------------");

        for i in 0..count {
            let current_addr = start_addr + (i * 4);

            let index = match current_addr.checked_sub(self.base) {
                Some(idx) => idx,
                None => {
                    println!("{:#010x}   ??????????   (Address out of bounds)", current_addr);
                    continue;
                }
            };

            if index + 4 > self.memory.len() {
                println!("{:#010x}   ??????????   (End of memory)", current_addr);
                break;
            }

            let bytes: [u8; 4] = self.memory[index..index+4].try_into().unwrap();
            let inst_u32 = u32::from_le_bytes(bytes);
            let inst = Inst::from(inst_u32);

            println!("{:#010x}   {:#010x}   {:?}", current_addr, inst_u32, inst);
        }
        println!("--------------------------------------\n");
    }

    pub fn fetch(&mut self) -> Inst {
        let pc = self.pc - self.base;
        let bytes = &self.memory[pc .. pc + 4];
        Inst::from(u32::from_le_bytes(bytes.try_into().unwrap()))
    }

    pub fn execute(&mut self) {
        loop {
            let inst = self.fetch();
            // println!("current inst: {:?}", inst);
            if let Err(trap) = self.execute_one_inst(inst) {
                self.handle_trap(trap);
            }
            // println!("current pc: {:x?}", self.pc);


            if self.pc == 0 {
                println!("All done! We will poweroff!");
                std::process::exit(0);
            }
        }
    }
}