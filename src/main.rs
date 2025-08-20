use std::collections::HashMap;
use std::convert::TryInto;

// 定义 256 位无符号整数（用于 EVM 的字长）
type U256 = [u8; 32];

// 虚拟机状态
struct VMState {
    memory: Vec<u8>,
    stack: Vec<U256>,
    storage: HashMap<U256, U256>,
    pc: usize, // 程序计数器
    gas: u64,
}

// 执行结果
enum ExecutionResult {
    Success(Vec<u8>),
    Revert(Vec<u8>),
    OutOfGas,
    InvalidInstruction,
    StackUnderflow,
}

// 指令集枚举
#[derive(Debug, Clone, Copy)]
enum Opcode {
    STOP = 0x00,
    ADD = 0x01,
    MUL = 0x02,
    // 更多指令...
    PUSH1 = 0x60,
    // 更多指令...
    JUMP = 0x56,
    JUMPI = 0x57,
    // 更多指令...
    JUMPDEST = 0x5B, // 跳转目的地指令
}

impl TryFrom<u8> for Opcode {
    type Error = ();
    
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x00 => Ok(Opcode::STOP),
            0x01 => Ok(Opcode::ADD),
            0x02 => Ok(Opcode::MUL),
            0x60 => Ok(Opcode::PUSH1),
            0x56 => Ok(Opcode::JUMP),
            0x57 => Ok(Opcode::JUMPI),
            // 更多指令映射...
            _ => Err(()),
        }
    }
}

// EVM 虚拟机
struct EVM {
    code: Vec<u8>,
    state: VMState,
}

impl EVM {
    fn new(code: Vec<u8>) -> Self {
        EVM {
            code,
            state: VMState {
                memory: Vec::new(),
                stack: Vec::new(),
                storage: HashMap::new(),
                pc: 0,
                gas: 1000000, // 初始 gas
            },
        }
    }
    
    // 执行字节码
    fn execute(&mut self) -> ExecutionResult {
        while self.state.pc < self.code.len() {
            if self.state.gas == 0 {
                return ExecutionResult::OutOfGas;
            }
            
            let opcode_byte = self.code[self.state.pc];
            self.state.pc += 1;
            
            let opcode = match Opcode::try_from(opcode_byte) {
                Ok(op) => op,
                Err(_) => return ExecutionResult::InvalidInstruction,
            };
            
            // 消耗基础 gas
            self.state.gas -= self.get_base_gas_cost(opcode);
            
            match self.execute_opcode(opcode) {
                Ok(should_continue) => {
                    if !should_continue {
                        break;
                    }
                }
                Err(e) => return e,
            }
        }
        
        ExecutionResult::Success(Vec::new()) // 简化返回
    }
    
    fn execute_opcode(&mut self, opcode: Opcode) -> Result<bool, ExecutionResult> {
        match opcode {
            Opcode::STOP => Ok(false),
            Opcode::ADD => {
                let a = self.pop()?;
                let b = self.pop()?;
                let result = self.u256_add(a, b);
                self.push(result);
                Ok(true)
            }
            Opcode::MUL => {
                let a = self.pop()?;
                let b = self.pop()?;
                let result = self.u256_mul(a, b);
                self.push(result);
                Ok(true)
            }
            Opcode::PUSH1 => {
                if self.state.pc >= self.code.len() {
                    return Err(ExecutionResult::InvalidInstruction);
                }
                let value = self.code[self.state.pc];
                self.state.pc += 1;
                
                let mut result = [0u8; 32];
                result[31] = value;
                self.push(result);
                Ok(true)
            }
            Opcode::JUMP => {
                let dest = self.pop()?;
                // 验证跳转目标有效性
                if self.is_valid_jump_destination(dest) {
                    self.state.pc = self.u256_to_usize(dest);
                    Ok(true)
                } else {
                    Err(ExecutionResult::InvalidInstruction)
                }
            }
            Opcode::JUMPI => {
                let dest = self.pop()?;
                let condition = self.pop()?;
                
                if !self.is_zero(condition) {
                    if self.is_valid_jump_destination(dest) {
                        self.state.pc = self.u256_to_usize(dest);
                    } else {
                        return Err(ExecutionResult::InvalidInstruction);
                    }
                }
                Ok(true)
            }
            // 其他指令实现...
            _ => Err(ExecutionResult::InvalidInstruction),
        }
    }
    
    // 辅助方法
    fn push(&mut self, value: U256) {
        self.state.stack.push(value);
    }
    
    fn pop(&mut self) -> Result<U256, ExecutionResult> {
        self.state.stack.pop().ok_or(ExecutionResult::StackUnderflow)
    }
    
    fn get_base_gas_cost(&self, opcode: Opcode) -> u64 {
        match opcode {
            Opcode::STOP => 0,
            Opcode::ADD => 3,
            Opcode::MUL => 5,
            Opcode::PUSH1 => 3,
            Opcode::JUMP => 8,
            Opcode::JUMPI => 10,
            Opcode::JUMPDEST => 11, // 跳转目的地指令的 gas 成本
           // _ => 1, // 默认值
        }
    }
    
    fn u256_add(&self, a: U256, b: U256) -> U256 {
        let mut result = [0u8; 32];
        let mut carry = 0u16;
        
        for i in (0..32).rev() {
            let sum = a[i] as u16 + b[i] as u16 + carry;
            result[i] = (sum & 0xFF) as u8;
            carry = sum >> 8;
        }
        
        result
    }
    
    fn u256_mul(&self, a: U256, b: U256) -> U256 {
        // 简化的乘法实现，实际需要完整的 256 位乘法
        let a_val = u128::from_be_bytes(a[16..32].try_into().unwrap());
        let b_val = u128::from_be_bytes(b[16..32].try_into().unwrap());
        let product = a_val * b_val;
        
        let mut result = [0u8; 32];
        result[16..32].copy_from_slice(&product.to_be_bytes());
        result
    }
    
    fn is_valid_jump_destination(&self, dest: U256) -> bool {
        let dest_usize = self.u256_to_usize(dest);
        dest_usize < self.code.len() && self.code[dest_usize] == Opcode::JUMPDEST as u8
    }
    
    fn u256_to_usize(&self, value: U256) -> usize {
        // 将 U256 的低 64 位转换为 usize
        let bytes: [u8; 8] = value[24..32].try_into().unwrap();
        u64::from_be_bytes(bytes) as usize
    }
    
    fn is_zero(&self, value: U256) -> bool {
        value.iter().all(|&x| x == 0)
    }
}

// 测试代码
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_add_operation() {
        // PUSH1 0x05, PUSH1 0x03, ADD
        let code = vec![0x60, 0x05, 0x60, 0x03, 0x01];
        let mut evm = EVM::new(code);
        
        match evm.execute() {
            ExecutionResult::Success(_) => {
                assert_eq!(evm.state.stack.len(), 1);
                let result = evm.state.stack[0];
                assert_eq!(result[31], 0x08); // 5 + 3 = 8
            }
            _ => panic!("Execution failed"),
        }
    }
    
    #[test]
    fn test_mul_operation() {
        // PUSH1 0x04, PUSH1 0x03, MUL
        let code = vec![0x60, 0x04, 0x60, 0x03, 0x02];
        let mut evm = EVM::new(code);
        
        match evm.execute() {
            ExecutionResult::Success(_) => {
                assert_eq!(evm.state.stack.len(), 1);
                let result = evm.state.stack[0];
                assert_eq!(result[31], 0x0C); // 4 * 3 = 12
            }
            _ => panic!("Execution failed"),
        }
    }
}

fn main() {
    println!("EVM implementation in Rust");
    
    // 示例：执行简单的加法
    let code = vec![0x60, 0x05, 0x60, 0x03, 0x01, 0x00]; // PUSH1 5, PUSH1 3, ADD, STOP
    let mut evm = EVM::new(code);
    
    match evm.execute() {
        ExecutionResult::Success(_) => {
            println!("Execution successful");
            if let Some(result) = evm.state.stack.last() {
                println!("Result: {}", result[31]);
            }
        }
        ExecutionResult::OutOfGas => println!("Out of gas"),
        ExecutionResult::InvalidInstruction => println!("Invalid instruction"),
        ExecutionResult::StackUnderflow => println!("Stack underflow"),
        ExecutionResult::Revert(_) => println!("Revert"),
    }
}
