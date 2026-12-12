use crate::crypto::{opaque_truth, unseal_blob, vault};

/// Custom register + stack bytecode Virtual Machine (JesterVM).
/// Executes sealed bytecode programs compiled at build time with
/// per-build randomized opcode permutation and opaque anti-analysis invariants.
pub struct JesterVm {
    regs: [u64; 16],
    stack: [u64; 64],
    sp: usize,
    shadow_acc: u64,
    op_lut: [u8; 256],
}

impl JesterVm {
    pub fn new() -> Self {
        // Reverse lookup table from randomized opcode byte -> logical opcode index (0..20)
        let mut op_lut = [0xFFu8; 256];
        for (logical, &encoded) in vault::VM_OP_MAP.iter().enumerate() {
            op_lut[encoded as usize] = logical as u8;
        }
        Self {
            regs: [0; 16],
            stack: [0; 64],
            sp: 0,
            shadow_acc: 0x4A4B_5247_5A5A_7713,
            op_lut,
        }
    }

    #[inline]
    fn push(&mut self, v: u64) {
        if self.sp < self.stack.len() {
            self.stack[self.sp] = v;
            self.sp += 1;
        }
    }

    #[inline]
    fn pop(&mut self) -> u64 {
        if self.sp > 0 {
            self.sp -= 1;
            self.stack[self.sp]
        } else {
            0
        }
    }

    /// Execute a sealed bytecode program with up to 8 input registers (r0..r7).
    /// Returns register r0.
    #[inline(never)]
    pub fn exec_sealed(&mut self, enc_prog: &[u8], tag: u32, inputs: &[u64]) -> u64 {
        let prog = unseal_blob(enc_prog, tag);
        let code = prog.as_slice();

        self.regs = [0; 16];
        self.sp = 0;
        for (i, &val) in inputs.iter().take(16).enumerate() {
            self.regs[i] = val;
        }

        let mut pc: usize = 0;
        let mut steps: u32 = 0;
        const MAX_STEPS: u32 = 2048;

        while pc < code.len() && steps < MAX_STEPS {
            steps += 1;
            let raw_op = code[pc];
            pc += 1;

            // Opaque state perturbation
            if opaque_truth(self.shadow_acc ^ (pc as u64)) {
                self.shadow_acc = self.shadow_acc
                    .rotate_left(5)
                    .wrapping_add((raw_op as u64).wrapping_mul(0x9E37));
            } else {
                // Dead branch never taken; complicates static CFG analysis
                self.regs[15] = self.regs[15].wrapping_add(raw_op as u64);
            }

            let logical = self.op_lut[raw_op as usize];
            match logical {
                0 => break, // HALT
                1 => {
                    // PUSH_IMM64
                    if pc + 8 > code.len() { break; }
                    let mut arr = [0u8; 8];
                    arr.copy_from_slice(&code[pc..pc + 8]);
                    pc += 8;
                    self.push(u64::from_le_bytes(arr));
                }
                2 => {
                    // LOAD_REG
                    if pc >= code.len() { break; }
                    let r = (code[pc] as usize) & 15;
                    pc += 1;
                    self.push(self.regs[r]);
                }
                3 => {
                    // STORE_REG
                    if pc >= code.len() { break; }
                    let r = (code[pc] as usize) & 15;
                    pc += 1;
                    self.regs[r] = self.pop();
                }
                4 => {
                    // ADD
                    let b = self.pop();
                    let a = self.pop();
                    self.push(a.saturating_add(b));
                }
                5 => {
                    // SUB
                    let b = self.pop();
                    let a = self.pop();
                    self.push(a.saturating_sub(b));
                }
                6 => {
                    // MUL
                    let b = self.pop();
                    let a = self.pop();
                    self.push(a.saturating_mul(b));
                }
                7 => {
                    // DIV
                    let b = self.pop();
                    let a = self.pop();
                    self.push(if b == 0 { 0 } else { a / b });
                }
                8 => {
                    // MOD
                    let b = self.pop();
                    let a = self.pop();
                    self.push(if b == 0 { 0 } else { a % b });
                }
                9 => {
                    // MIN
                    let b = self.pop();
                    let a = self.pop();
                    self.push(a.min(b));
                }
                10 => {
                    // MAX
                    let b = self.pop();
                    let a = self.pop();
                    self.push(a.max(b));
                }
                11 => {
                    // CMP_GE
                    let b = self.pop();
                    let a = self.pop();
                    self.push(if a >= b { 1 } else { 0 });
                }
                12 => {
                    // CMP_EQ
                    let b = self.pop();
                    let a = self.pop();
                    self.push(if a == b { 1 } else { 0 });
                }
                13 => {
                    // JZ
                    if pc + 2 > code.len() { break; }
                    let target = u16::from_le_bytes([code[pc], code[pc + 1]]) as usize;
                    pc += 2;
                    if self.pop() == 0 && target < code.len() {
                        pc = target;
                    }
                }
                14 => {
                    // JMP
                    if pc + 2 > code.len() { break; }
                    let target = u16::from_le_bytes([code[pc], code[pc + 1]]) as usize;
                    pc += 2;
                    if target < code.len() {
                        pc = target;
                    }
                }
                15 => {
                    // DUP
                    if self.sp > 0 {
                        let top = self.stack[self.sp - 1];
                        self.push(top);
                    }
                }
                16 => {
                    // SWAP
                    if self.sp >= 2 {
                        self.stack.swap(self.sp - 1, self.sp - 2);
                    }
                }
                17 => {
                    // MIX_ENTROPY
                    let v = self.pop();
                    self.shadow_acc ^= v.rotate_left(13);
                    self.push(self.shadow_acc);
                }
                18 => {
                    // CLAMP(val, lo, hi)
                    let hi = self.pop();
                    let lo = self.pop();
                    let val = self.pop();
                    self.push(val.clamp(lo, hi));
                }
                19 => {
                    // NOP_DECOY
                    if pc < code.len() {
                        let noise = code[pc] as u64;
                        pc += 1;
                        self.shadow_acc ^= noise.wrapping_mul(0x517C_C1B7);
                    }
                }
                _ => break,
            }
        }

        self.regs[0]
    }
}
